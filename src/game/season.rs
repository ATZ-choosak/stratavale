//! The four seasons, which follow from how many days have gone by.

/// Days in one season.
pub const SEASON_DAYS: u32 = 7;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Season {
    /// Hot and dry.
    #[default]
    Summer,
    Rainy,
    /// Dry and mild: the good growing weather.
    Cool,
    Snow,
}

impl Season {
    pub fn of(day: u32) -> Self {
        match day / SEASON_DAYS % 4 {
            0 => Season::Summer,
            1 => Season::Rainy,
            2 => Season::Cool,
            _ => Season::Snow,
        }
    }

    /// Which day of its season `day` is, counted from 1.
    pub fn day_in(day: u32) -> u32 {
        day % SEASON_DAYS + 1
    }

    pub fn name(self) -> &'static str {
        match self {
            Season::Summer => "Summer",
            Season::Rainy => "Rainy season",
            Season::Cool => "Cool season",
            Season::Snow => "Snow season",
        }
    }

    /// How much warmer or colder than usual the open air is.
    pub fn warmth(self, daylight: f32) -> f32 {
        match self {
            Season::Summer => 0.3 * daylight,
            Season::Rainy => -0.05,
            Season::Cool => -0.15,
            Season::Snow => -0.45,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_year_is_four_weeks() {
        assert_eq!(Season::of(0), Season::Summer);
        assert_eq!(Season::of(7), Season::Rainy);
        assert_eq!(Season::of(27), Season::Snow);
        assert_eq!(Season::of(28), Season::Summer);
        assert_eq!(Season::day_in(8), 2);
    }
}
