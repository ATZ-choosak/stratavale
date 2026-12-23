//! Health and breath.

pub const MAX_HEALTH: f32 = 20.0;
pub const MAX_AIR: f32 = 10.0;
/// How long the red flash of being hurt lasts.
const HURT_SECONDS: f32 = 0.9;

/// Health and breath, only used in survival.
pub struct Vitals {
    pub health: f32,
    pub air: f32,
    since_hurt: f32,
    lava_timer: f32,
    drown_timer: f32,
}

impl Default for Vitals {
    fn default() -> Self {
        Self { health: MAX_HEALTH, air: MAX_AIR, since_hurt: 100.0, lava_timer: 0.0, drown_timer: 0.0 }
    }
}

impl Vitals {
    pub fn dead(&self) -> bool {
        self.health <= 0.0
    }

    /// 1 just after damage, fading to 0.
    pub fn flash(&self) -> f32 {
        (1.0 - self.since_hurt / HURT_SECONDS).max(0.0)
    }

    pub fn hurt(&mut self, amount: f32) {
        self.health = (self.health - amount).max(0.0);
        self.since_hurt = 0.0;
    }

    pub fn update(&mut self, dt: f32, fallen: f32, in_lava: bool, head_underwater: bool) {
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
            self.air = (self.air - dt).max(0.0);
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

        if !self.dead() && self.since_hurt > 5.0 {
            self.health = (self.health + dt / 2.0).min(MAX_HEALTH);
        }
    }
}
