//! Time of day, weather and the colours they give the world.

use glam::Vec3;

use super::season::{SEASON_DAYS, Season};
use crate::noise;

/// Real seconds for a full day and night.
pub const DAY_SECONDS: f32 = 600.0;

/// Named times for the creative "skip time" button: 0 is sunrise.
pub const PHASES: [(&str, f32); 4] = [("Morning", 0.08), ("Noon", 0.25), ("Evening", 0.48), ("Night", 0.75)];

/// How long a bolt of lightning is visible.
const BOLT_SECONDS: f32 = 0.28;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Weather {
    #[default]
    Clear,
    Rain,
    /// Heavy slanting rain, wind and lightning.
    Storm,
    /// Snow falls everywhere but the desert and settles on the ground.
    Snow,
}

impl Weather {
    pub const ALL: [Weather; 4] = [Weather::Clear, Weather::Rain, Weather::Storm, Weather::Snow];

    pub fn name(self) -> &'static str {
        match self {
            Weather::Clear => "Clear",
            Weather::Rain => "Rain",
            Weather::Storm => "Thunderstorm",
            Weather::Snow => "Snow",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.name().eq_ignore_ascii_case(name))
    }

    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

/// A lightning strike, placed relative to the viewer.
#[derive(Clone, Copy, Debug)]
pub struct Bolt {
    /// Direction from the viewer, in radians, and distance in blocks.
    pub angle: f32,
    pub distance: f32,
    pub seed: u64,
    pub age: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Environment {
    /// Days gone by, which turns the moon.
    pub day: u32,
    /// 0..1: 0 sunrise, 0.25 noon, 0.5 sunset, 0.75 midnight.
    pub time: f32,
    pub weather: Weather,
    /// How much is falling, easing between 0 and 1.
    pub rain: f32,
    /// How stormy it is, easing between 0 and 1.
    pub storm: f32,
    /// Snow lying on the ground, 0..1.
    pub snow_cover: f32,
    pub bolt: Option<Bolt>,
    /// Seconds until the next lightning.
    strike_wait: f32,
    strikes: u64,
    /// Seconds until the weather changes.
    remaining: f32,
    changes: u32,
}

impl Environment {
    pub fn new(time: f32, weather: Weather) -> Self {
        let mut env = Self {
            day: 0,
            time,
            weather,
            rain: 0.0,
            storm: 0.0,
            snow_cover: 0.0,
            bolt: None,
            strike_wait: 2.0,
            strikes: 0,
            remaining: 0.0,
            changes: 0,
        };
        env.settle();
        env.remaining = env.spell(0);
        env
    }

    /// Jumps to how this weather looks once it has been going for a while.
    pub fn settle(&mut self) {
        self.rain = (self.weather != Weather::Clear) as u32 as f32;
        self.storm = (self.weather == Weather::Storm) as u32 as f32;
        self.snow_cover = self.lying_snow();
    }

    pub fn season(&self) -> Season {
        Season::of(self.day)
    }

    /// How much snow the ground tends toward.
    fn lying_snow(&self) -> f32 {
        match (self.weather, self.season()) {
            (Weather::Snow, _) => 1.0,
            (_, Season::Snow) => 0.6,
            _ => 0.0,
        }
    }

    /// Moves to the first morning of the next season.
    pub fn skip_season(&mut self) {
        let before = self.season();
        self.day = (self.day / SEASON_DAYS + 1) * SEASON_DAYS;
        self.season_turned(before);
        self.settle();
    }

    /// Rain freezes when the snow season comes, and snow stops when it goes.
    fn season_turned(&mut self, before: Season) {
        let now = self.season();
        if now == before {
            return;
        }
        if now == Season::Snow && matches!(self.weather, Weather::Rain | Weather::Storm) {
            self.weather = Weather::Snow;
        } else if now != Season::Snow && self.weather == Weather::Snow {
            self.weather = Weather::Clear;
        }
    }

    fn roll(&self, seed: u64, salt: i32) -> f32 {
        (noise::hash(seed, self.changes as i32, salt, 9) % 1000) as f32 / 1000.0
    }

    /// How long a spell lasts: clear weather outlasts the rest.
    fn spell(&self, seed: u64) -> f32 {
        let r = self.roll(seed, 9);
        // How long the sky stays clear between spells depends on the season.
        let dry = match self.season() {
            Season::Summer | Season::Cool => 1.6,
            Season::Rainy => 0.5,
            Season::Snow => 1.0,
        };
        if self.weather == Weather::Clear { (180.0 + r * 280.0) * dry } else { 70.0 + r * 110.0 }
    }

    pub fn set_weather(&mut self, weather: Weather, seed: u64) {
        self.weather = weather;
        self.changes += 1;
        self.remaining = self.spell(seed);
    }

    /// What follows the current weather when it changes by itself.
    fn following(&self, seed: u64) -> Weather {
        if self.weather != Weather::Clear {
            return Weather::Clear;
        }
        match (self.season(), self.roll(seed, 4)) {
            (Season::Snow, _) => Weather::Snow,
            (Season::Rainy, r) if r < 0.65 => Weather::Rain,
            (Season::Rainy, _) => Weather::Storm,
            (Season::Summer, r) if r < 0.15 => Weather::Rain,
            (Season::Summer, r) if r < 0.3 => Weather::Storm,
            (Season::Cool, r) if r < 0.15 => Weather::Rain,
            _ => Weather::Clear,
        }
    }

    pub fn update(&mut self, dt: f32, day_cycle: bool, seed: u64) {
        if day_cycle {
            let next = self.time + dt / DAY_SECONDS;
            let before = self.season();
            self.day = self.day.wrapping_add(next.floor() as u32);
            self.season_turned(before);
            self.time = next.rem_euclid(1.0);
        }
        self.remaining -= dt;
        if self.remaining <= 0.0 {
            self.set_weather(self.following(seed), seed);
        }
        let ease = |value: &mut f32, on: bool, seconds: f32| {
            let target = on as u32 as f32;
            *value += (target - *value).clamp(-dt / seconds, dt / seconds);
        };
        ease(&mut self.rain, self.weather != Weather::Clear, 6.0);
        ease(&mut self.storm, self.weather == Weather::Storm, 6.0);
        // Snow builds up over most of a minute and melts more slowly.
        let snowing = self.weather == Weather::Snow;
        let target = self.lying_snow();
        let step = dt / if snowing { 45.0 } else { 70.0 };
        self.snow_cover += (target - self.snow_cover).clamp(-step, step);

        if let Some(bolt) = &mut self.bolt {
            bolt.age += dt;
            if bolt.age > BOLT_SECONDS {
                self.bolt = None;
            }
        }
        if self.weather == Weather::Storm && self.storm > 0.6 {
            self.strike_wait -= dt;
            if self.strike_wait <= 0.0 {
                self.strike(seed);
            }
        }
    }

    pub fn strike(&mut self, seed: u64) {
        self.strikes += 1;
        let h = noise::hash(seed, self.strikes as i32, 3, 1);
        let r = |shift: u32| ((h >> shift) % 1000) as f32 / 1000.0;
        self.bolt =
            Some(Bolt { angle: r(0) * std::f32::consts::TAU, distance: 35.0 + r(10) * 55.0, seed: h, age: 0.0 });
        self.strike_wait = 2.5 + r(20) * 7.0;
    }

    /// Brightness of the lightning right now: two quick flickers.
    pub fn flash(&self) -> f32 {
        self.bolt.map_or(0.0, |b| {
            let second = if b.age > 0.12 { 0.7 * (-(b.age - 0.12) * 18.0).exp() } else { 0.0 };
            ((-b.age * 22.0).exp() + second).min(1.0)
        })
    }

    /// The colours of the sky and the light under the current conditions.
    pub fn sky(&self) -> SkyState {
        let mut sky = sky(self.time, self.rain);
        sky.moon_phase = self.moon_phase() as f32 / 8.0;
        // A full moon lights the night better than a sliver.
        if sky.sun_direction.y < 0.0 {
            let full = 1.0 - (sky.moon_phase * 2.0 - 1.0).abs();
            sky.light_color *= 0.35 + 0.9 * full;
        }
        let (storm, flash) = (self.storm, self.flash());
        // Thunder clouds are much darker than rain clouds.
        sky.ambient *= 1.0 - 0.35 * storm;
        sky.zenith *= 1.0 - 0.55 * storm;
        sky.horizon *= 1.0 - 0.5 * storm;
        // A snowfall is pale and soft instead of grey.
        let snowing = if self.weather == Weather::Snow { self.rain } else { 0.0 };
        let pale = Vec3::new(0.52, 0.57, 0.65) * (0.1 + 0.9 * sky.daylight);
        sky.zenith = sky.zenith.lerp(pale * 0.8, snowing * 0.8);
        sky.horizon = sky.horizon.lerp(pale, snowing * 0.8);
        sky.ambient = sky.ambient.lerp(sky.ambient * 1.4, snowing);

        let white = Vec3::new(0.85, 0.9, 1.15) * flash;
        sky.ambient += white * 0.9;
        sky.zenith += white * 0.35;
        sky.horizon += white * 0.5;

        sky.snow_cover = self.snow_cover;
        sky.season = self.season() as u32 as f32;
        sky.wind = 1.0 + 1.2 * self.rain + 2.6 * storm - 0.6 * snowing;
        sky.thickness = (0.3 * self.rain + 0.15 * storm + 0.2 * snowing).min(0.55);
        sky
    }

    /// Jumps to the next named time and returns its name.
    pub fn skip_time(&mut self) -> &'static str {
        let next = PHASES.iter().find(|p| p.1 > self.time + 0.01).unwrap_or(&PHASES[0]);
        if next.1 < self.time {
            self.day = self.day.wrapping_add(1);
        }
        self.time = next.1;
        next.0
    }

    /// 0 new moon, 4 full, in eight steps; it waxes, then wanes.
    pub fn moon_phase(&self) -> u32 {
        (self.day % 8 + 1) % 8
    }

    pub fn phase_name(&self) -> &'static str {
        match self.time {
            t if !(0.03..0.97).contains(&t) => "Sunrise",
            t if t < 0.18 => "Morning",
            t if t < 0.36 => "Noon",
            t if t < 0.54 => "Evening",
            _ => "Night",
        }
    }
}

/// Colours are linear light.
#[derive(Clone, Copy, Debug)]
pub struct SkyState {
    pub sun_direction: Vec3,
    /// Direction of whatever casts shadows: the sun by day, the moon by night.
    pub light_direction: Vec3,
    pub light_color: Vec3,
    pub ambient: Vec3,
    pub zenith: Vec3,
    pub horizon: Vec3,
    /// 0 at night to 1 in full day.
    pub daylight: f32,
    /// Cloud cover, 0..1.
    pub rain: f32,
    pub snow_cover: f32,
    /// How hard leaves and grass are blown; 1 on a calm day.
    pub wind: f32,
    /// How much closer the fog is than on a clear day, 0..1.
    pub thickness: f32,
    /// 0..1 round the cycle: 0 new, 0.5 full.
    /// 0 summer up to 3 snow, for the colour of growing things.
    pub season: f32,
    pub moon_phase: f32,
}

fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The sky for a time of day under `rain` amount of cloud.
pub fn sky(time: f32, rain: f32) -> SkyState {
    let angle = time * std::f32::consts::TAU;
    let sun = Vec3::new(angle.cos(), angle.sin(), 0.32).normalize();
    let height = angle.sin();
    let daylight = smooth(-0.12, 0.25, height);
    // Warm glow while the sun is near the horizon.
    let dusk = 1.0 - smooth(0.02, 0.38, height.abs());

    let moonlit = height < 0.0;
    let light_direction = if moonlit { -sun } else { sun };
    let noon = Vec3::new(1.35, 1.24, 1.05);
    let low = Vec3::new(1.25, 0.55, 0.22);
    let moon = Vec3::new(0.09, 0.12, 0.2);
    // Fades out at the horizon, so switching from sun to moon is invisible.
    let strength = smooth(0.0, 0.14, height.abs());
    let direct = if moonlit { moon } else { noon.lerp(low, dusk) };
    let light_color = direct * strength * (1.0 - 0.85 * rain);

    let ambient = Vec3::new(0.045, 0.058, 0.1).lerp(Vec3::new(0.36, 0.43, 0.55), daylight);

    let zenith = Vec3::new(0.002, 0.004, 0.014).lerp(Vec3::new(0.11, 0.27, 0.68), daylight);
    let horizon = Vec3::new(0.008, 0.013, 0.033)
        .lerp(Vec3::new(0.45, 0.62, 0.83), daylight)
        .lerp(Vec3::new(0.82, 0.3, 0.11), dusk * 0.85 * smooth(-0.3, 0.0, height));
    let overcast = Vec3::new(0.2, 0.23, 0.27) * (0.08 + 0.92 * daylight);

    SkyState {
        sun_direction: sun,
        light_direction,
        light_color,
        ambient: ambient.lerp(ambient * 0.75, rain),
        zenith: zenith.lerp(overcast * 0.7, rain),
        horizon: horizon.lerp(overcast, rain),
        daylight,
        rain,
        snow_cover: 0.0,
        wind: 1.0,
        thickness: 0.3 * rain,
        moon_phase: 0.5,
        season: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noon_is_bright_and_midnight_is_dark() {
        let (noon, night) = (sky(0.25, 0.0), sky(0.75, 0.0));
        assert!(noon.sun_direction.y > 0.9 && night.sun_direction.y < -0.9);
        assert!(noon.daylight > 0.99 && night.daylight < 0.01);
        assert!(noon.light_color.length() > night.light_color.length() * 5.0);
        assert!(night.light_direction.y > 0.0, "the moon lights the night");
        assert!(sky(0.25, 1.0).light_color.length() < noon.light_color.length() * 0.2);
    }

    #[test]
    fn weather_changes_by_itself_and_time_wraps() {
        let mut env = Environment::new(0.99, Weather::Clear);
        env.day = 7;
        env.update(12.0, true, 1);
        assert!(env.time < 0.05);
        env.update(1000.0, false, 1);
        assert_ne!(env.weather, Weather::Clear);
        env.update(3.0, false, 1);
        assert!(env.rain > 0.4);
        assert_eq!(env.skip_time(), "Morning");
        for weather in Weather::ALL {
            assert_eq!(Weather::from_name(weather.name()), Some(weather));
        }
    }

    #[test]
    fn storms_flash_and_snow_settles() {
        let mut storm = Environment::new(0.25, Weather::Storm);
        let dark = storm.sky().ambient.length();
        storm.update(2.5, false, 1);
        assert!(storm.bolt.is_some() && storm.flash() > 0.9);
        assert!(storm.sky().ambient.length() > dark * 2.0);
        storm.update(1.0, false, 1);
        assert_eq!(storm.flash(), 0.0);

        let mut snow = Environment::new(0.25, Weather::Clear);
        snow.set_weather(Weather::Snow, 1);
        snow.update(20.0, false, 1);
        assert!(snow.snow_cover > 0.3 && snow.bolt.is_none());
    }
}
