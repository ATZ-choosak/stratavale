//! Bows and muskets.

use super::*;
use crate::game::terrain::raycast_until;

/// Seconds to draw a bow fully, and the least that looses an arrow.
pub const DRAW_SECONDS: f32 = 0.9;
const LEAST_DRAW: f32 = 0.2;
/// Speed of an arrow barely drawn and fully drawn.
const ARROW_SLOW: f32 = 14.0;
const ARROW_FAST: f32 = 36.0;
const ARROW_FALL: f32 = 16.0;
/// Damage of an arrow at full speed.
const ARROW_HARM: f32 = 9.0;
const ARROW_LIFE: f32 = 8.0;
/// An arrow landing this close startles game.
const ARROW_HEARD: f32 = 6.0;
pub const RELOAD_SECONDS: f32 = 3.5;
const GUN_RANGE: f32 = 56.0;

#[derive(Clone, Debug)]
pub struct Arrow {
    pub id: u32,
    pub position: Vec3,
    pub velocity: Vec3,
    pub age: f32,
}

/// A musket ball's damage: enough for a bear close up, much less far off.
fn ball_harm(distance: f32) -> f32 {
    30.0 - 16.0 * ((distance - 10.0) / 38.0).clamp(0.0, 1.0)
}

/// How far along a ray the first solid block is.
fn wall(origin: Vec3, direction: Vec3, reach: f32, terrain: &impl Terrain) -> Option<f32> {
    let hit = raycast_until(origin, direction, reach, terrain, Block::is_solid)?;
    mobs::ray_box(origin, direction, hit.block.as_vec3(), hit.block.as_vec3() + Vec3::ONE)
}

impl Session {
    /// Puts an undrawn bow back at rest.
    pub fn lower_weapon(&mut self) {
        self.draw = 0.0;
    }

    /// The right button with a bow or musket in hand; false if neither is.
    pub(super) fn wield(&mut self, held: bool, fresh: bool, dt: f32, terrain: &impl Terrain) -> bool {
        // Still letting go of the click that opened a station.
        let stale = held && self.place_wait.is_infinite();
        match self.inventory.selected_block() {
            Some(Block::Bow) if !stale => self.bow(held, fresh, dt),
            Some(Block::Musket) if !stale => self.musket(fresh, dt, terrain),
            Some(Block::Bow | Block::Musket) => {}
            _ => return false,
        }
        self.eating = 0.0;
        true
    }

    fn has_ammunition(&mut self, ammunition: Block, fresh: bool, lack: &str) -> bool {
        let has = self.mode != Mode::Survival || self.inventory.count(ammunition) > 0;
        if !has && fresh {
            self.note = Some((lack.to_string(), NOTE_SHOWN));
        }
        has
    }

    fn spend(&mut self, ammunition: Block) {
        if self.mode == Mode::Survival {
            self.inventory.remove(ammunition, 1);
        }
    }

    fn bow(&mut self, held: bool, fresh: bool, dt: f32) {
        if held {
            if self.has_ammunition(Block::Arrow, fresh, "No arrows: make some at a workbench") {
                self.draw = (self.draw + dt).min(DRAW_SECONDS);
            }
            return;
        }
        let drawn = std::mem::take(&mut self.draw);
        if drawn < LEAST_DRAW {
            return;
        }
        let power = drawn / DRAW_SECONDS;
        let look = self.player.look_direction();
        self.spend(Block::Arrow);
        self.recoil = 1.0;
        self.arrows.push(Arrow {
            id: crate::game::fresh_id(),
            position: self.player.eye(),
            velocity: look * (ARROW_SLOW + (ARROW_FAST - ARROW_SLOW) * power),
            age: 0.0,
        });
        self.cues.push((Cue::Twang, None));
    }

    fn musket(&mut self, fresh: bool, dt: f32, terrain: &impl Terrain) {
        // Loading takes both hands, so it only goes on while the gun is held.
        self.reload = (self.reload - dt).max(0.0);
        if !fresh || self.reload > 0.0 || !self.has_ammunition(Block::Bullet, fresh, "No musket balls") {
            return;
        }
        self.spend(Block::Bullet);
        self.reload = RELOAD_SECONDS;
        let (eye, look) = (self.player.eye(), self.player.look_direction());
        let reach = wall(eye, look, GUN_RANGE, terrain).unwrap_or(GUN_RANGE);
        let animal = self.mobs.raycast(eye, look, reach);
        if let Some((index, distance)) = self.bandits.raycast(eye, look, animal.map_or(reach, |(_, d)| d)) {
            self.wound_bandit(index, ball_harm(distance));
        } else if let Some((index, distance)) = animal {
            let bear = self.mobs.list[index].kind == mobs::Kind::Bear;
            if self.mobs.shoot(index, self.player.position, ball_harm(distance)) && bear {
                self.notice(GameEvent::CleanShot);
            }
        }
        self.mobs.bang(eye);
        self.smoke.push((eye + look * 0.9 - Vec3::Y * 0.15, look));
        self.player.pitch = (self.player.pitch + 0.035).min(1.55);
        self.cues.push((Cue::Shot, None));
    }

    pub(super) fn fly_arrows(&mut self, dt: f32, terrain: &impl Terrain) {
        self.recoil = (self.recoil - dt * 3.0).max(0.0);
        let survival = self.mode == Mode::Survival;
        let mut flying = std::mem::take(&mut self.arrows);
        flying.retain_mut(|arrow| {
            arrow.age += dt;
            if terrain.block(arrow.position.floor().as_ivec3()).is_water() {
                arrow.velocity *= 1.0 - (dt * 6.0).min(1.0);
            }
            arrow.velocity.y -= ARROW_FALL * dt;
            let step = arrow.velocity * dt;
            let (along, length) = (step.normalize_or_zero(), step.length());
            let wall = wall(arrow.position, along, length, terrain).filter(|&d| d <= length);
            let mob = self.mobs.raycast(arrow.position, along, wall.unwrap_or(length));
            let nearest = mob.map_or(wall.unwrap_or(length), |(_, d)| d);
            if let Some((index, _)) = self.bandits.raycast(arrow.position, along, nearest) {
                let harm = ARROW_HARM * (arrow.velocity.length() / ARROW_FAST).min(1.0);
                self.wound_bandit(index, harm);
                return false;
            }
            if let Some((index, distance)) = mob {
                let at = arrow.position + along * distance;
                let harm = ARROW_HARM * (arrow.velocity.length() / ARROW_FAST).min(1.0);
                self.mobs.shoot(index, arrow.position - arrow.velocity, harm);
                self.cues.push((Cue::Hit, Some(at)));
                // Half of those that strike home can be used again.
                if survival && noise::hash(at.x.to_bits() as u64, at.z.to_bits() as i32, 3, 7).is_multiple_of(2) {
                    self.drops.throw(at, Vec3::ZERO, Block::Arrow);
                }
                return false;
            }
            if let Some(distance) = wall {
                let at = arrow.position + along * (distance - 0.2).max(0.0);
                self.mobs.startle(at, ARROW_HEARD, 3.0);
                self.cues.push((Cue::Thud, Some(at)));
                if survival {
                    self.drops.throw(at, Vec3::ZERO, Block::Arrow);
                }
                return false;
            }
            arrow.position += step;
            arrow.age < ARROW_LIFE && arrow.position.y > -10.0
        });
        self.arrows = flying;
    }
}
