//! Health, breath, hunger and body temperature.

pub const MAX_HEALTH: f32 = 20.0;
pub const MAX_AIR: f32 = 10.0;
pub const MAX_FOOD: f32 = 20.0;
/// Health only mends on a stomach at least this full.
const WELL_FED: f32 = 14.0;
/// Hunger at or below this is felt: no sprinting.
pub const HUNGRY: f32 = 6.0;
/// Seconds of standing about that use one point of food.
const SECONDS_PER_FOOD: f32 = 40.0;
/// Body temperature beyond this shows, and beyond `HARSH` it hurts.
pub const FELT: f32 = 0.45;
const HARSH: f32 = 0.72;
/// Cold and heat wear health down only this far.
const WEATHER_FLOOR: f32 = 6.0;
/// How long the red flash of being hurt lasts.
const HURT_SECONDS: f32 = 0.9;

/// Only used in survival.
pub struct Vitals {
    pub health: f32,
    pub air: f32,
    pub food: f32,
    /// Body temperature: -1 freezing, 0 comfortable, 1 sweltering.
    pub warmth: f32,
    /// How soaked, 0..1.
    pub wet: f32,
    since_hurt: f32,
    lava_timer: f32,
    drown_timer: f32,
    starve_timer: f32,
    weather_timer: f32,
}

impl Default for Vitals {
    fn default() -> Self {
        Self {
            health: MAX_HEALTH,
            air: MAX_AIR,
            food: MAX_FOOD,
            warmth: 0.0,
            wet: 0.0,
            since_hurt: 100.0,
            lava_timer: 0.0,
            drown_timer: 0.0,
            starve_timer: 0.0,
            weather_timer: 0.0,
        }
    }
}

/// How many times longer a breath lasts out of an air tank.
const TANK_LASTS: f32 = 15.0;

impl Vitals {
    pub fn dead(&self) -> bool {
        self.health <= 0.0
    }

    /// As told by the machine that keeps count.
    pub fn told([health, air, food, warmth, wet, flash]: [f32; 6]) -> Self {
        let since_hurt = if flash > 0.0 { (1.0 - flash) * HURT_SECONDS } else { 100.0 };
        Self { health, air, food, warmth, wet, since_hurt, ..Self::default() }
    }

    /// 1 just after damage, fading to 0.
    pub fn flash(&self) -> f32 {
        (1.0 - self.since_hurt / HURT_SECONDS).max(0.0)
    }

    pub fn hurt(&mut self, amount: f32) {
        self.health = (self.health - amount).max(0.0);
        self.since_hurt = 0.0;
    }

    pub fn update(&mut self, dt: f32, fallen: f32, in_lava: bool, head_underwater: bool, tank: bool) {
        self.since_hurt += dt;

        // The first three blocks of a fall are free.
        let damage = (fallen - 3.0).floor();
        if damage > 0.0 {
            self.hurt(damage);
        }

        if in_lava {
            self.lava_timer -= dt;
            if self.lava_timer <= 0.0 {
                self.lava_timer = 0.5;
                self.hurt(4.0);
            }
        } else {
            self.lava_timer = 0.0;
        }

        if head_underwater {
            self.air = (self.air - if tank { dt / TANK_LASTS } else { dt }).max(0.0);
            if self.air == 0.0 {
                self.drown_timer += dt;
                if self.drown_timer >= 1.0 {
                    self.drown_timer = 0.0;
                    self.hurt(2.0);
                }
            }
        } else {
            self.air = (self.air + dt * 4.0).min(MAX_AIR);
            self.drown_timer = 0.0;
        }

        if !self.dead() && self.since_hurt > 5.0 && self.food >= WELL_FED && self.health < MAX_HEALTH {
            self.health = (self.health + dt / 2.0).min(MAX_HEALTH);
            // Mending takes food.
            self.food = (self.food - dt / 8.0).max(0.0);
        }
    }

    /// Uses up food; `effort` is 1 at rest. An empty stomach slowly kills.
    pub fn digest(&mut self, dt: f32, effort: f32) {
        self.food = (self.food - dt * effort / SECONDS_PER_FOOD).max(0.0);
        if self.food > 0.0 {
            self.starve_timer = 0.0;
            return;
        }
        self.starve_timer += dt;
        if self.starve_timer >= 4.0 {
            self.starve_timer = 0.0;
            self.hurt(1.0);
        }
    }

    pub fn eat(&mut self, amount: f32) {
        self.food = (self.food + amount).min(MAX_FOOD);
    }

    /// Moves body temperature toward that of the surroundings.
    pub fn feel(&mut self, dt: f32, around: f32, swimming: bool, rained_on: bool) {
        self.wet = if swimming {
            1.0
        } else if rained_on {
            (self.wet + dt / 15.0).min(1.0)
        } else {
            (self.wet - dt / 25.0 * (1.0 + around.max(0.0) * 2.0)).max(0.0)
        };
        // Wet clothes chill, unless it is hot anyway.
        let around = if around < FELT { around - 0.3 * self.wet } else { around - 0.4 * self.wet };
        self.warmth += (around.clamp(-1.0, 1.0) - self.warmth) * (dt / 14.0).min(1.0);

        if self.warmth.abs() < HARSH {
            self.weather_timer = 0.0;
            return;
        }
        self.weather_timer += dt;
        if self.weather_timer >= 4.0 {
            self.weather_timer = 0.0;
            if self.health > WEATHER_FLOOR {
                self.hurt(1.0);
            }
        }
    }
}
