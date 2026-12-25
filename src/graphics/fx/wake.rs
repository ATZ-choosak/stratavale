//! The drops that oars, screws and splashes throw into the air. The waves
//! themselves are the water surface; see `game::ripples`.

use super::*;
use crate::game::vehicles::{Splash, SplashKind};

const FOAM: [u8; 3] = [222, 236, 244];

struct Bead {
    at: Vec3,
    velocity: Vec3,
    /// The surface it falls back into.
    floor: f32,
}

#[derive(Default)]
pub struct Wake {
    beads: Vec<Bead>,
    thrown: u64,
}

impl Wake {
    pub fn add(&mut self, splash: Splash) {
        let (beads, up) = match splash.kind {
            SplashKind::Oar => (5, 2.0),
            SplashKind::Churn => (4, 2.6),
            SplashKind::Plunge => (24, 3.5),
            SplashKind::Wake if splash.strength > 0.9 => (3, 1.8),
            _ => (0, 0.0),
        };
        for _ in 0..beads {
            self.thrown += 1;
            let roll = |salt| (noise::hash(self.thrown, salt, 7, 3) % 1000) as f32 / 1000.0;
            let turn = roll(1) * std::f32::consts::TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin()) * (0.3 + roll(2));
            self.beads.push(Bead {
                at: splash.at + out * 0.2,
                velocity: out + Vec3::Y * up * (0.5 + roll(3) * 0.7),
                floor: splash.at.y,
            });
        }
    }

    pub fn update(&mut self, dt: f32) {
        for bead in &mut self.beads {
            bead.velocity.y -= 12.0 * dt;
            bead.at += bead.velocity * dt;
        }
        self.beads.retain(|b| b.at.y > b.floor - 0.05 || b.velocity.y > 0.0);
    }

    pub fn clear(&mut self) {
        self.beads.clear();
    }

    pub fn append(&self, out: &mut Vec<FxVertex>, light: Vec3) {
        for bead in &self.beads {
            cuboid(out, Mat4::from_translation(bead.at), Vec3::splat(0.028), light, |_| FOAM);
        }
    }
}
