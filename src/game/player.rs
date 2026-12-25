//! First-person movement: walking, jumping, swimming, flying and collision.

use glam::{IVec3, Vec3};

use crate::world::block::{Block, Fluid};

const HALF_WIDTH: f32 = 0.3;
const HEIGHT: f32 = 1.8;
const EYE: f32 = 1.62;
const GRAVITY: f32 = 28.0;
const JUMP_SPEED: f32 = 8.6;
const WALK_SPEED: f32 = 4.6;
const SPRINT_SPEED: f32 = 7.4;
const FLY_SPEED: f32 = 14.0;
const FLY_SPRINT_SPEED: f32 = 36.0;
/// Longest distance moved between collision checks.
const MAX_STEP: f32 = 0.25;

/// The push of flowing water or lava at a point, in blocks per second.
pub(super) fn current_at(point: Vec3, block_at: &impl Fn(IVec3) -> Block) -> Vec3 {
    let cell = point.floor().as_ivec3();
    let Some((fluid, level)) = block_at(cell).fluid() else { return Vec3::ZERO };
    let mut flow = Vec3::ZERO;
    for d in [IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z] {
        let neighbor = block_at(cell + d);
        // Flow runs from strong toward weak, and off ledges into air.
        let slope = match neighbor.fluid() {
            Some((f, l)) if f == fluid => l as f32 - level as f32,
            None if neighbor == Block::Air => 1.0,
            _ => 0.0,
        };
        flow += d.as_vec3() * slope;
    }
    flow.normalize_or_zero() * if fluid == Fluid::Water { 1.5 } else { 0.5 }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Input {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub descend: bool,
    pub sprint: bool,
}

pub struct Player {
    /// Centre of the feet.
    pub position: Vec3,
    pub velocity: Vec3,
    /// Radians; 0 looks toward +X.
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub flying: bool,
    /// Slows walking when below 1.
    pub pace: f32,
    /// Speeds swimming when above 1.
    pub fins: f32,
    /// Highest point since last standing, for fall damage.
    fall_peak: f32,
}

impl Player {
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
            flying: false,
            pace: 1.0,
            fins: 1.0,
            fall_peak: position.y,
        }
    }

    /// Moves instantly, without counting the change as a fall.
    pub fn teleport(&mut self, position: Vec3) {
        self.position = position;
        self.velocity = Vec3::ZERO;
        self.fall_peak = position.y;
        self.on_ground = false;
    }

    /// Whether the player's box overlaps the block cell at `cell`.
    pub fn overlaps(&self, cell: IVec3) -> bool {
        let lo = self.position - Vec3::new(HALF_WIDTH, 0.0, HALF_WIDTH);
        let hi = self.position + Vec3::new(HALF_WIDTH, HEIGHT, HALF_WIDTH);
        let min = cell.as_vec3();
        lo.cmplt(min + Vec3::ONE).all() && hi.cmpgt(min).all()
    }

    /// Whether someone standing at `position` is in the way of a shut door or
    /// the low body of a bed.
    pub fn meets_panel(position: Vec3, cell: IVec3, door: Block) -> bool {
        let Some((low, high)) = door.partial_box() else { return false };
        let lo = position - Vec3::new(HALF_WIDTH, 0.0, HALF_WIDTH);
        let hi = position + Vec3::new(HALF_WIDTH, HEIGHT, HALF_WIDTH);
        let cell = cell.as_vec3();
        lo.cmplt(cell + Vec3::from(high)).all() && hi.cmpgt(cell + Vec3::from(low)).all()
    }

    pub fn eye(&self) -> Vec3 {
        self.position + Vec3::new(0.0, EYE, 0.0)
    }

    pub fn look_direction(&self) -> Vec3 {
        Vec3::new(self.yaw.cos() * self.pitch.cos(), self.pitch.sin(), self.yaw.sin() * self.pitch.cos())
    }

    pub fn turn(&mut self, dx: f32, dy: f32) {
        self.yaw = (self.yaw + dx).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch - dy).clamp(-1.55, 1.55);
    }

    /// Advances one frame. Returns how far the player fell if they just landed.
    pub fn update(&mut self, input: Input, dt: f32, block_at: &impl Fn(IVec3) -> Block) -> f32 {
        let was_on_ground = self.on_ground;
        let forward = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin());
        let right = Vec3::new(-forward.z, 0.0, forward.x);
        let axis = |plus: bool, minus: bool| (plus as i32 - minus as i32) as f32;
        let wish =
            (forward * axis(input.forward, input.back) + right * axis(input.right, input.left)).normalize_or_zero();

        let liquid = |p: Vec3| block_at(p.floor().as_ivec3()).is_liquid();
        let in_liquid = liquid(self.position + Vec3::new(0.0, 0.4, 0.0));

        // Right under, a swimmer goes where they look.
        let diving = in_liquid && !self.flying && liquid(self.eye() + Vec3::Y * 0.15);
        let speed = if self.flying {
            if input.sprint { FLY_SPRINT_SPEED } else { FLY_SPEED }
        } else {
            let base = if input.sprint { SPRINT_SPEED } else { WALK_SPEED };
            if in_liquid { base * 0.6 * self.fins } else { base * self.pace }
        };

        // Movement follows the keys at once: no easing, so no drifting.
        let wish = if diving {
            let ahead = self.look_direction() * axis(input.forward, input.back);
            (ahead + right * axis(input.right, input.left)).normalize_or_zero()
        } else {
            wish
        };
        self.velocity.x = wish.x * speed;
        self.velocity.z = wish.z * speed;

        if self.flying {
            self.velocity.y = axis(input.jump, input.descend) * speed;
        } else if in_liquid {
            let target = if input.jump {
                4.2 * self.fins
            } else if input.descend {
                -4.2 * self.fins
            } else if diving {
                // Hangs in the water, sinking only slowly.
                wish.y * speed - 0.3
            } else {
                -2.4
            };
            self.velocity.y += (target - self.velocity.y) * (1.0 - (-14.0 * dt).exp());
        } else {
            if input.jump && self.on_ground {
                self.velocity.y = JUMP_SPEED;
            }
            self.velocity.y = (self.velocity.y - GRAVITY * dt).max(-60.0);
        }

        let current = if self.flying { Vec3::ZERO } else { current_at(self.position + Vec3::Y * 0.4, block_at) };
        let motion = (self.velocity + current) * dt;
        let steps = (motion.abs().max_element() / MAX_STEP).ceil().max(1.0) as u32;
        let step = motion / steps as f32;
        self.on_ground = false;
        let mut blocked = [false; 3];
        for _ in 0..steps {
            for axis in [1, 0, 2] {
                if !blocked[axis] && step[axis] != 0.0 {
                    blocked[axis] = self.move_axis(axis, step[axis], block_at);
                }
            }
        }
        for axis in 0..3 {
            if blocked[axis] {
                self.velocity[axis] = 0.0;
            }
        }

        // Jumping at a ledge while swimming climbs out of the water.
        if in_liquid && input.jump && (blocked[0] || blocked[2]) && !self.flying {
            self.velocity.y = 6.0;
        }

        // A small probe keeps "standing" stable at very high frame rates.
        if !self.on_ground && self.velocity.y <= 0.0 {
            self.on_ground = Self::collides(self.position - Vec3::new(0.0, 0.01, 0.0), block_at);
        }

        let soft = self.flying || in_liquid || block_at(self.position.floor().as_ivec3()).is_liquid();
        let fallen = (self.fall_peak - self.position.y).max(0.0);
        if soft || self.on_ground {
            self.fall_peak = self.position.y;
        } else {
            self.fall_peak = self.fall_peak.max(self.position.y);
        }
        if !soft && self.on_ground && !was_on_ground { fallen } else { 0.0 }
    }

    /// Whether the player's box at `position` overlaps a solid block.
    pub fn collides(position: Vec3, block_at: &impl Fn(IVec3) -> Block) -> bool {
        let lo = (position - Vec3::new(HALF_WIDTH, 0.0, HALF_WIDTH)).floor().as_ivec3();
        let hi = (position + Vec3::new(HALF_WIDTH, HEIGHT, HALF_WIDTH) - Vec3::splat(1e-4)).floor().as_ivec3();
        (lo.y..=hi.y).any(|y| {
            (lo.z..=hi.z).any(|z| {
                (lo.x..=hi.x).any(|x| {
                    let cell = IVec3::new(x, y, z);
                    let block = block_at(cell);
                    // Only the plank of a door is in the way, not its whole cell.
                    block.is_solid() && (block.partial_box().is_none() || Self::meets_panel(position, cell, block))
                })
            })
        })
    }

    /// Moves along one axis; returns true if something stopped the movement.
    fn move_axis(&mut self, axis: usize, delta: f32, block_at: &impl Fn(IVec3) -> Block) -> bool {
        let mut next = self.position;
        next[axis] += delta;
        if !Self::collides(next, block_at) {
            self.position = next;
            return false;
        }
        // Snap flush against the block face that was hit.
        let (before, after) = match axis {
            1 => (0.0, HEIGHT),
            _ => (HALF_WIDTH, HALF_WIDTH),
        };
        let mut snapped = self.position;
        snapped[axis] = if delta > 0.0 {
            (next[axis] + after).floor() - after - 1e-3
        } else {
            (next[axis] - before).floor() + 1.0 + before + 1e-3
        };
        if (snapped[axis] - self.position[axis]) * delta > 0.0 && !Self::collides(snapped, block_at) {
            self.position = snapped;
        }
        if axis == 1 && delta < 0.0 {
            self.on_ground = true;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Floor up to y = 9 and a tall wall at x = 5.
    fn room(p: IVec3) -> Block {
        if p.y < 10 || p.x == 5 { Block::Stone } else { Block::Air }
    }

    fn run(player: &mut Player, input: Input, seconds: f32) {
        for _ in 0..(seconds * 60.0) as u32 {
            player.update(input, 1.0 / 60.0, &room);
        }
    }

    #[test]
    fn falls_and_lands_on_the_floor() {
        let mut p = Player::new(Vec3::new(0.5, 30.0, 0.5));
        run(&mut p, Input::default(), 3.0);
        assert!(p.on_ground);
        assert!((p.position.y - 10.0).abs() < 0.01, "{}", p.position.y);
    }

    #[test]
    fn divers_go_where_they_look_and_hang_in_the_water() {
        let sea = |p: IVec3| if p.y < 0 { Block::Stone } else { Block::Water };
        let swum = |pitch: f32, forward: bool, fins: f32| {
            let mut p = Player::new(Vec3::new(0.5, 40.0, 0.5));
            (p.pitch, p.fins) = (pitch, fins);
            for _ in 0..60 {
                p.update(Input { forward, ..Default::default() }, 1.0 / 60.0, &sea);
            }
            p.position - Vec3::new(0.5, 40.0, 0.5)
        };
        assert!(swum(0.0, false, 1.0).y > -0.5, "sinks like a stone");
        assert!(swum(-1.2, true, 1.0).y < -1.8 && swum(1.2, true, 1.0).y > 1.5);
        assert!(swum(0.0, true, 1.5).x > swum(0.0, true, 1.0).x * 1.4);
    }

    #[test]
    fn walls_stop_walking() {
        let mut p = Player::new(Vec3::new(0.5, 10.01, 0.5));
        run(&mut p, Input { forward: true, sprint: true, ..Default::default() }, 3.0);
        assert!((p.position.x - (5.0 - HALF_WIDTH)).abs() < 0.01, "{}", p.position.x);
    }

    #[test]
    fn jump_clears_more_than_one_block() {
        let mut p = Player::new(Vec3::new(0.5, 10.01, 0.5));
        run(&mut p, Input::default(), 0.2);
        let mut highest = p.position.y;
        for _ in 0..60 {
            p.update(Input { jump: true, ..Default::default() }, 1.0 / 60.0, &room);
            highest = highest.max(p.position.y);
        }
        assert!((11.1..11.6).contains(&highest), "{highest}");
    }

    #[test]
    fn a_long_frame_does_not_tunnel_through_the_floor() {
        let mut p = Player::new(Vec3::new(0.5, 40.0, 0.5));
        p.velocity.y = -60.0;
        p.update(Input::default(), 1.0, &room);
        assert!(p.position.y >= 10.0, "{}", p.position.y);
    }
}
