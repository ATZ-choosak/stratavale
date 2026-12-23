//! Player preferences, stored as `key=value` lines.

/// One adjustable entry on the settings screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setting {
    Distance,
    Sensitivity,
    Fov,
    Vsync,
    Shadows,
    Bobbing,
    Clouds,
    DayCycle,
    Volume,
}

impl Setting {
    pub const ALL: [Setting; 9] = [
        Setting::Distance,
        Setting::Sensitivity,
        Setting::Fov,
        Setting::Vsync,
        Setting::Shadows,
        Setting::Bobbing,
        Setting::Clouds,
        Setting::DayCycle,
        Setting::Volume,
    ];

    /// On/off settings have a single button instead of - and +.
    pub fn is_switch(self) -> bool {
        !matches!(self, Setting::Distance | Setting::Sensitivity | Setting::Fov | Setting::Volume)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    /// View radius in chunks.
    pub distance: i32,
    /// Mouse speed, 1..=30.
    pub sensitivity: i32,
    /// Vertical field of view in degrees.
    pub fov: i32,
    pub vsync: bool,
    pub shadows: bool,
    pub bobbing: bool,
    pub clouds: bool,
    pub day_cycle: bool,
    /// Loudness of all sounds, 0..=10.
    pub volume: i32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            distance: 10,
            sensitivity: 10,
            fov: 75,
            vsync: true,
            shadows: true,
            bobbing: true,
            clouds: true,
            day_cycle: true,
            volume: 7,
        }
    }
}

impl Settings {
    /// Steps a number up or down, or flips a switch.
    pub fn adjust(&mut self, setting: Setting, step: i32) {
        match setting {
            Setting::Distance => self.distance = (self.distance + step).clamp(3, 24),
            Setting::Sensitivity => self.sensitivity = (self.sensitivity + step).clamp(1, 30),
            Setting::Fov => self.fov = (self.fov + step * 5).clamp(50, 110),
            Setting::Vsync => self.vsync = !self.vsync,
            Setting::Shadows => self.shadows = !self.shadows,
            Setting::Bobbing => self.bobbing = !self.bobbing,
            Setting::Clouds => self.clouds = !self.clouds,
            Setting::DayCycle => self.day_cycle = !self.day_cycle,
            Setting::Volume => self.volume = (self.volume + step).clamp(0, 10),
        }
    }

    pub fn label(&self, setting: Setting) -> String {
        let switch = |on: bool| if on { "On" } else { "Off" };
        match setting {
            Setting::Distance => format!("View distance: {}", self.distance),
            Setting::Sensitivity => format!("Mouse speed: {}", self.sensitivity),
            Setting::Fov => format!("Field of view: {}", self.fov),
            Setting::Vsync => format!("VSync: {}", switch(self.vsync)),
            Setting::Shadows => format!("Shadows: {}", switch(self.shadows)),
            Setting::Bobbing => format!("Head bob: {}", switch(self.bobbing)),
            Setting::Clouds => format!("Clouds: {}", switch(self.clouds)),
            Setting::DayCycle => format!("Day and night: {}", switch(self.day_cycle)),
            Setting::Volume => format!("Volume: {}", self.volume),
        }
    }

    pub fn to_text(&self) -> String {
        format!(
            "distance={}\nsensitivity={}\nfov={}\nvsync={}\nshadows={}\nbobbing={}\nclouds={}\nday_cycle={}\nvolume={}\n",
            self.distance,
            self.sensitivity,
            self.fov,
            self.vsync,
            self.shadows,
            self.bobbing,
            self.clouds,
            self.day_cycle,
            self.volume,
        )
    }

    /// Unknown or broken lines keep their default value.
    pub fn from_text(text: &str) -> Self {
        let mut s = Self::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let number = value.trim().parse::<i32>().ok();
            let flag = value.trim().parse::<bool>().ok();
            match key.trim() {
                "distance" => s.distance = number.unwrap_or(s.distance).clamp(3, 24),
                "sensitivity" => s.sensitivity = number.unwrap_or(s.sensitivity).clamp(1, 30),
                "fov" => s.fov = number.unwrap_or(s.fov).clamp(50, 110),
                "vsync" => s.vsync = flag.unwrap_or(s.vsync),
                "shadows" => s.shadows = flag.unwrap_or(s.shadows),
                "bobbing" => s.bobbing = flag.unwrap_or(s.bobbing),
                "clouds" => s.clouds = flag.unwrap_or(s.clouds),
                "day_cycle" => s.day_cycle = flag.unwrap_or(s.day_cycle),
                "volume" => s.volume = number.unwrap_or(s.volume).clamp(0, 10),
                _ => {}
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trip_and_limits() {
        let mut s = Settings::default();
        for setting in Setting::ALL {
            s.adjust(setting, 1);
        }
        assert_eq!(Settings::from_text(&s.to_text()), s);
        assert_eq!(Settings::from_text("fov=900\ndistance=nonsense\n").fov, 110);
    }
}
