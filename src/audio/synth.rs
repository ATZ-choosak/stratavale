//! Every sound in the game, made from noise and tones when the game starts.

use std::f32::consts::{PI, TAU};

use crate::noise;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    Stone,
    Dirt,
    Grass,
    Sand,
    Wood,
    Leaves,
    Snow,
    Splash,
    Bucket,
    Pour,
    Pickup,
    Hurt,
    Click,
    Thump,
    Thunder,
    Pig,
    Cow,
    Bear,
    Fish,
    Eat,
    /// Something burning up in lava.
    Fizz,
    Bow,
    Gun,
    Deer,
    Rabbit,
    /// Loops.
    Rain,
    Wind,
}

impl Sound {
    pub const ALL: [Sound; 27] = [
        Sound::Stone,
        Sound::Dirt,
        Sound::Grass,
        Sound::Sand,
        Sound::Wood,
        Sound::Leaves,
        Sound::Snow,
        Sound::Splash,
        Sound::Bucket,
        Sound::Pour,
        Sound::Pickup,
        Sound::Hurt,
        Sound::Click,
        Sound::Thump,
        Sound::Thunder,
        Sound::Pig,
        Sound::Cow,
        Sound::Bear,
        Sound::Fish,
        Sound::Eat,
        Sound::Fizz,
        Sound::Bow,
        Sound::Gun,
        Sound::Deer,
        Sound::Rabbit,
        Sound::Rain,
        Sound::Wind,
    ];
}

/// A stream of white noise from -1 to 1.
struct Hiss(u64);

impl Hiss {
    fn next(&mut self) -> f32 {
        self.0 += 1;
        (noise::hash(self.0, 3, 5, 7) % 20_001) as f32 / 10_000.0 - 1.0
    }
}

/// A one-pole low-pass filter; `cutoff` is in hertz.
#[derive(Default)]
struct Low(f32);

impl Low {
    fn run(&mut self, x: f32, cutoff: f32, rate: f32) -> f32 {
        let a = 1.0 - (-TAU * cutoff / rate).exp();
        self.0 += a * (x - self.0);
        self.0
    }
}

/// Noise between two frequencies, shaped by `envelope` over time in seconds.
fn band(seconds: f32, rate: f32, seed: u64, low: f32, high: f32, envelope: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut hiss = Hiss(seed << 32);
    let (mut a, mut b) = (Low::default(), Low::default());
    (0..(seconds * rate) as usize)
        .map(|i| {
            let x = hiss.next();
            let top = a.run(x, high, rate);
            (top - b.run(top, low, rate)) * envelope(i as f32 / rate)
        })
        .collect()
}

/// A tone whose pitch and loudness follow functions of time; `buzz` adds
/// overtones for a voice-like sound.
fn tone(seconds: f32, rate: f32, buzz: u32, pitch: impl Fn(f32) -> f32, envelope: impl Fn(f32) -> f32) -> Vec<f32> {
    let mut phase = 0.0_f32;
    (0..(seconds * rate) as usize)
        .map(|i| {
            let t = i as f32 / rate;
            phase = (phase + pitch(t) / rate).fract();
            let wave: f32 = (1..=buzz).map(|n| (TAU * phase * n as f32).sin() / n as f32).sum();
            wave * envelope(t)
        })
        .collect()
}

fn mix(into: &mut Vec<f32>, other: &[f32], gain: f32, at: usize) {
    into.resize(into.len().max(at + other.len()), 0.0);
    for (a, b) in into[at..].iter_mut().zip(other) {
        *a += b * gain;
    }
}

/// Scales to a given peak.
fn level(mut samples: Vec<f32>, peak: f32) -> Vec<f32> {
    let top = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs())).max(1e-6);
    samples.iter_mut().for_each(|s| *s *= peak / top);
    samples
}

/// Rises in `attack` seconds, then dies away at `decay` per second.
fn hit(t: f32, attack: f32, decay: f32) -> f32 {
    (t / attack).min(1.0) * (-t * decay).exp()
}

/// Smooth rise and fall over the whole length.
fn swell(t: f32, seconds: f32) -> f32 {
    (PI * (t / seconds).clamp(0.0, 1.0)).sin()
}

/// Several tiny bursts close together, for gravel, leaves and snow.
fn crunch(rate: f32, seed: u64, grains: u32, seconds: f32, low: f32, high: f32) -> Vec<f32> {
    let mut out = Vec::new();
    let mut hiss = Hiss((seed + 90) << 32);
    for g in 0..grains {
        let at = (g as f32 + hiss.next().abs() * 0.6) / grains as f32 * seconds;
        let grain = band(0.05, rate, seed + g as u64 * 7, low, high, |t| hit(t, 0.002, 90.0));
        mix(&mut out, &grain, 1.0 - 0.6 * g as f32 / grains as f32, (at * rate) as usize);
    }
    out
}

/// A loop that joins its end to its start without a click.
fn seamless(mut samples: Vec<f32>, overlap: usize) -> Vec<f32> {
    let n = samples.len() - overlap;
    for i in 0..overlap {
        let t = i as f32 / overlap as f32;
        samples[i] = samples[i] * t + samples[n + i] * (1.0 - t);
    }
    samples.truncate(n);
    samples
}

fn drops(rate: f32, seed: u64, count: u32, seconds: f32) -> Vec<f32> {
    let mut out = vec![0.0; (seconds * rate) as usize];
    let mut hiss = Hiss(seed << 32);
    for _ in 0..count {
        let at = (hiss.next() * 0.5 + 0.5) * (seconds - 0.05);
        let pitch = 900.0 + (hiss.next() * 0.5 + 0.5) * 1800.0;
        let drop = tone(0.03, rate, 1, |t| pitch * (1.0 + t * 12.0), |t| hit(t, 0.002, 140.0));
        mix(&mut out, &drop, 0.2 + 0.8 * hiss.next().abs(), (at * rate) as usize);
    }
    out
}

/// The samples of `sound` at `rate` samples a second.
pub fn make(sound: Sound, rate: f32) -> Vec<f32> {
    match sound {
        Sound::Stone => {
            let mut s = band(0.18, rate, 1, 500.0, 3500.0, |t| hit(t, 0.002, 30.0));
            mix(&mut s, &tone(0.1, rate, 1, |_| 190.0, |t| hit(t, 0.002, 45.0)), 0.25, 0);
            level(s, 0.7)
        }
        Sound::Dirt => level(band(0.2, rate, 2, 80.0, 700.0, |t| hit(t, 0.008, 24.0)), 0.7),
        Sound::Grass => level(crunch(rate, 3, 5, 0.12, 900.0, 4000.0), 0.5),
        Sound::Sand => level(band(0.22, rate, 4, 1200.0, 5000.0, |t| hit(t, 0.02, 18.0)), 0.45),
        Sound::Wood => {
            let mut s = tone(0.16, rate, 3, |t| 210.0 - t * 300.0, |t| hit(t, 0.002, 32.0));
            mix(&mut s, &band(0.05, rate, 5, 700.0, 2500.0, |t| hit(t, 0.001, 80.0)), 1.6, 0);
            level(s, 0.65)
        }
        Sound::Leaves => level(crunch(rate, 6, 8, 0.2, 2000.0, 7000.0), 0.4),
        Sound::Snow => level(crunch(rate, 7, 9, 0.16, 600.0, 2600.0), 0.5),
        Sound::Splash => {
            let mut s = band(0.6, rate, 8, 300.0, 3000.0, |t| hit(t, 0.01, 8.0));
            mix(&mut s, &drops(rate, 9, 14, 0.5), 0.35, (0.05 * rate) as usize);
            level(s, 0.6)
        }
        Sound::Bucket => {
            // Two metal partials and a gulp of water.
            let mut s = tone(0.35, rate, 1, |_| 620.0, |t| hit(t, 0.002, 14.0));
            mix(&mut s, &tone(0.35, rate, 1, |_| 1010.0, |t| hit(t, 0.002, 18.0)), 0.6, 0);
            mix(&mut s, &tone(0.2, rate, 1, |t| 220.0 + t * 1500.0, |t| swell(t, 0.2)), 0.8, (0.06 * rate) as usize);
            level(s, 0.5)
        }
        Sound::Pour => {
            let mut s = band(0.55, rate, 10, 400.0, 2200.0, |t| swell(t, 0.55));
            mix(&mut s, &drops(rate, 11, 24, 0.55), 0.3, 0);
            level(s, 0.55)
        }
        Sound::Pickup => level(tone(0.11, rate, 1, |t| 520.0 + t * 5200.0, |t| hit(t, 0.004, 26.0)), 0.4),
        Sound::Hurt => {
            let mut s = tone(0.28, rate, 5, |t| 190.0 - t * 280.0, |t| hit(t, 0.008, 12.0));
            mix(&mut s, &band(0.1, rate, 12, 200.0, 1200.0, |t| hit(t, 0.002, 40.0)), 1.2, 0);
            level(s, 0.6)
        }
        Sound::Click => level(tone(0.05, rate, 2, |_| 880.0, |t| hit(t, 0.001, 110.0)), 0.3),
        Sound::Thump => {
            let mut s = tone(0.14, rate, 1, |t| 150.0 - t * 500.0, |t| hit(t, 0.002, 30.0));
            mix(&mut s, &band(0.08, rate, 13, 100.0, 900.0, |t| hit(t, 0.001, 60.0)), 1.5, 0);
            level(s, 0.6)
        }
        Sound::Thunder => {
            // A sharp crack, then a long uneven rumble.
            let mut s = band(0.35, rate, 14, 200.0, 4000.0, |t| hit(t, 0.004, 14.0));
            let rumble = band(4.0, rate, 15, 25.0, 140.0, |t| {
                hit(t, 0.12, 0.85) * (0.65 + 0.35 * (t * 9.0).sin() * (t * 3.7).sin()) * (1.0 - t / 4.0)
            });
            let rumble = level(rumble, 1.0);
            mix(&mut s, &rumble, 0.9, (0.05 * rate) as usize);
            level(s, 0.95)
        }
        Sound::Pig => {
            // Two short nasal grunts.
            let mut s = Vec::new();
            for (at, high) in [(0.0, 150.0), (0.19, 125.0)] {
                let grunt = tone(
                    0.14,
                    rate,
                    9,
                    |t| high + (t * 120.0).sin() * 18.0 - t * 180.0,
                    |t| swell(t, 0.14) * (0.6 + 0.4 * (TAU * 38.0 * t).sin()),
                );
                mix(&mut s, &grunt, 1.0, (at * rate) as usize);
            }
            level(s, 0.5)
        }
        Sound::Cow => {
            let s = tone(1.1, rate, 7, |t| 105.0 + swell(t, 1.1) * 28.0, |t| swell(t, 1.1).powf(0.6));
            let mut soft = Low::default();
            level(s.into_iter().map(|x| soft.run(x, 750.0, rate)).collect(), 0.55)
        }
        Sound::Bear => {
            let mut s =
                tone(0.8, rate, 8, |t| 72.0 - t * 14.0, |t| swell(t, 0.8) * (0.55 + 0.45 * (TAU * 23.0 * t).sin()));
            mix(&mut s, &band(0.8, rate, 16, 100.0, 600.0, |t| swell(t, 0.8)), 2.0, 0);
            level(s, 0.65)
        }
        Sound::Fish => level(drops(rate, 17, 5, 0.25), 0.3),
        Sound::Eat => level(crunch(rate, 21, 5, 0.14, 300.0, 2400.0), 0.45),
        Sound::Fizz => level(band(0.6, rate, 22, 1500.0, 8000.0, |t| hit(t, 0.005, 6.0)), 0.4),
        Sound::Bow => {
            // The string slaps and hums.
            let mut s = tone(0.22, rate, 4, |t| 170.0 - t * 90.0, |t| hit(t, 0.002, 22.0));
            mix(&mut s, &band(0.06, rate, 23, 900.0, 4000.0, |t| hit(t, 0.001, 70.0)), 1.0, 0);
            level(s, 0.55)
        }
        Sound::Gun => {
            // A hard crack over a low boom that rolls away.
            let mut s = band(0.25, rate, 24, 300.0, 6000.0, |t| hit(t, 0.001, 22.0));
            let boom = level(band(1.2, rate, 25, 30.0, 260.0, |t| hit(t, 0.004, 5.0) * (1.0 - t / 1.2)), 1.0);
            mix(&mut s, &boom, 0.8, 0);
            level(s, 0.95)
        }
        // A short snorting bark.
        Sound::Deer => {
            let mut s = tone(0.22, rate, 6, |t| 310.0 - t * 520.0, |t| swell(t, 0.22).powf(0.5));
            mix(&mut s, &band(0.22, rate, 26, 400.0, 1800.0, |t| swell(t, 0.22)), 1.4, 0);
            level(s, 0.45)
        }
        Sound::Rabbit => level(tone(0.09, rate, 2, |t| 900.0 + t * 2600.0, |t| swell(t, 0.09)), 0.25),
        Sound::Rain => {
            let mut s = band(3.3, rate, 18, 500.0, 6000.0, |_| 1.0);
            mix(&mut s, &drops(rate, 19, 260, 3.3), 0.25, 0);
            seamless(level(s, 0.5), (0.3 * rate) as usize)
        }
        Sound::Wind => {
            let s =
                band(8.5, rate, 20, 90.0, 520.0, |t| 0.65 + 0.25 * (TAU * t / 4.0).sin() + 0.1 * (TAU * t / 1.6).sin());
            seamless(level(s, 0.6), (0.5 * rate) as usize)
        }
    }
}

/// Writes every sound as a WAV file, to listen to outside the game.
pub fn export(folder: &std::path::Path, rate: u32) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    for sound in Sound::ALL {
        let samples = make(sound, rate as f32);
        let data = samples.len() as u32 * 2;
        let mut wav = Vec::with_capacity(44 + data as usize);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        for n in [16, 1 | 1 << 16, rate, rate * 2, 2 | 16 << 16] {
            wav.extend_from_slice(&n.to_le_bytes());
        }
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data.to_le_bytes());
        for s in samples {
            wav.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        std::fs::write(folder.join(format!("{sound:?}.wav").to_lowercase()), wav)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_audible_and_never_clips() {
        for sound in Sound::ALL {
            let s = make(sound, 22_050.0);
            let peak = s.iter().fold(0.0_f32, |m, x| m.max(x.abs()));
            assert!(s.iter().all(|x| x.is_finite()), "{sound:?}");
            assert!((0.2..=1.0).contains(&peak), "{sound:?} peaks at {peak}");
            // One-off sounds must end quietly, or they click.
            if !matches!(sound, Sound::Rain | Sound::Wind) {
                assert!(s[s.len() - 1].abs() < 0.08, "{sound:?} ends at {}", s[s.len() - 1]);
            }
        }
    }
}
