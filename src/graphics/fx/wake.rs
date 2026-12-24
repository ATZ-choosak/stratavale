//! What boats do to the water: crests opening out behind, rings, foam and
//! drops thrown in the air.

use super::*;
use crate::game::vehicles::{Splash, SplashKind};

const FOAM: [u8; 3] = [222, 236, 244];
const CREST: [u8; 3] = [176, 208, 230];
/// Marks kept at once; the oldest go first.
const MOST: usize = 400;

struct Mark {
    splash: Splash,
    age: f32,
}

struct Bead {
    at: Vec3,
    velocity: Vec3,
    /// The surface it falls back into.
    floor: f32,
}

#[derive(Default)]
pub struct Wake {
    marks: Vec<Mark>,
    beads: Vec<Bead>,
    thrown: u64,
}

fn life(kind: SplashKind) -> f32 {
    match kind {
        SplashKind::Wake => 2.6,
        SplashKind::Churn => 1.1,
        SplashKind::Oar => 1.3,
        SplashKind::Ring => 2.4,
        SplashKind::Plunge => 1.8,
    }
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
        self.marks.push(Mark { splash, age: 0.0 });
        if self.marks.len() > MOST {
            self.marks.remove(0);
        }
    }

    pub fn update(&mut self, dt: f32) {
        for mark in &mut self.marks {
            mark.age += dt;
        }
        self.marks.retain(|m| m.age < life(m.splash.kind));
        for bead in &mut self.beads {
            bead.velocity.y -= 12.0 * dt;
            bead.at += bead.velocity * dt;
        }
        self.beads.retain(|b| b.at.y > b.floor - 0.05 || b.velocity.y > 0.0);
    }

    pub fn clear(&mut self) {
        self.marks.clear();
        self.beads.clear();
    }

    pub fn append(&self, out: &mut Vec<FxVertex>, light: Vec3) {
        for mark in &self.marks {
            let s = mark.splash;
            let t = mark.age / life(s.kind);
            let fade = (1.0 - t) * (1.0 - t);
            let at = s.at + Vec3::Y * 0.025;
            let ahead = Vec3::new(s.heading.cos(), 0.0, s.heading.sin());
            let side = Vec3::new(-ahead.z, 0.0, ahead.x);
            match s.kind {
                SplashKind::Wake => {
                    // Two crests that move apart, swept back like a V.
                    for way in [-1.0, 1.0] {
                        let spread = side * way;
                        let centre = at + spread * (0.3 + mark.age * 0.85);
                        let along = (ahead - spread * 0.45).normalize() * (0.28 + t * 0.2);
                        let across = spread * (0.05 + t * 0.07);
                        let alpha = (fade * 200.0 * s.strength.min(1.0)) as u8;
                        strip(out, centre, along, across, tint(FOAM, light, alpha));
                        let trough = centre - spread * (0.2 + t * 0.15) - Vec3::Y * 0.004;
                        strip(out, trough, along, across * 1.6, tint(CREST, light, alpha / 3));
                    }
                    let half = 0.14 + t * 0.3;
                    strip(out, at, ahead * half, side * half, tint(FOAM, light, (fade * 70.0 * s.strength) as u8));
                }
                SplashKind::Churn => {
                    for i in 0..3 {
                        let jig = (i as f32 * 2.4 + mark.age * 9.0).sin() * 0.18;
                        let spot = at + side * jig - ahead * (i as f32 * 0.14) + Vec3::Y * 0.005;
                        let half = 0.07 + t * 0.14;
                        strip(out, spot, ahead * half, side * half, tint(FOAM, light, (fade * 180.0) as u8));
                    }
                }
                SplashKind::Oar => ring(out, at, 0.1 + mark.age * 0.55, tint(FOAM, light, (fade * 190.0) as u8)),
                SplashKind::Ring => {
                    ring(out, at, s.strength + mark.age * 0.35, tint(CREST, light, (fade * 110.0) as u8));
                }
                SplashKind::Plunge => {
                    for i in 0..3 {
                        let radius = 0.4 + (mark.age - i as f32 * 0.18).max(0.0) * 1.6;
                        ring(out, at, radius, tint(FOAM, light, (fade * 210.0) as u8));
                    }
                }
            }
        }
        for bead in &self.beads {
            cuboid(out, Mat4::from_translation(bead.at), Vec3::splat(0.028), light, |_| FOAM);
        }
    }
}

/// A flat four-sided patch lying on the water.
fn strip(out: &mut Vec<FxVertex>, centre: Vec3, along: Vec3, across: Vec3, color: [u8; 4]) {
    let corners = [centre - along - across, centre + along - across, centre + along + across, centre - along + across];
    quad(out, corners, color, 0.0, 0.0);
}

fn ring(out: &mut Vec<FxVertex>, centre: Vec3, radius: f32, color: [u8; 4]) {
    const STEPS: usize = 18;
    let point = |i: usize, r: f32| {
        let turn = i as f32 / STEPS as f32 * std::f32::consts::TAU;
        centre + Vec3::new(turn.cos() * r, 0.0, turn.sin() * r)
    };
    for i in 0..STEPS {
        let corners = [point(i, radius), point(i + 1, radius), point(i + 1, radius + 0.06), point(i, radius + 0.06)];
        quad(out, corners, color, 0.0, 0.0);
    }
}
