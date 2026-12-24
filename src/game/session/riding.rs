//! Building, driving, loading and mending carts and boats.

use super::*;
use crate::game::SLOTS;
use crate::game::terrain::raycast_until;
use crate::game::vehicles::{Craft, FODDER_REACH, Vehicle};

/// How near a cow must be to be put to the cart.
const HITCH_REACH: f32 = 6.0;
/// Planks mend this much.
const PATCH: f32 = 6.0;
/// What a cow will pull a cart for.
const FODDER: [Block; 5] = [Block::TallGrass, Block::Corn, Block::MorningGlory, Block::Cabbage, Block::Rice];

impl Session {
    /// The vehicle looked at, nearer than any block, and how far it is.
    fn facing(&self, terrain: &impl Terrain) -> Option<(usize, f32)> {
        let (eye, look) = (self.player.eye(), self.player.look_direction());
        let wall = self
            .target(terrain)
            .and_then(|h| mobs::ray_box(eye, look, h.block.as_vec3(), h.block.as_vec3() + Vec3::ONE))
            .unwrap_or(REACH);
        self.vehicles
            .iter()
            .enumerate()
            .filter(|&(i, _)| self.riding != Some(i))
            .filter_map(|(i, v)| v.hit(eye, look).map(|d| (i, d)))
            .filter(|&(_, d)| d <= wall.min(REACH))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Left button on a vehicle: three knocks pack it up. False if none is
    /// in the way.
    pub(super) fn knock(&mut self, terrain: &impl Terrain) -> bool {
        let Some((index, _)) = self.facing(terrain) else { return false };
        if self.attack_wait > 0.0 {
            return true;
        }
        self.attack_wait = STRIKE;
        self.cues.push((Cue::Dig(Block::Planks), None));
        let survival = self.mode == Mode::Survival;
        let vehicle = &mut self.vehicles[index];
        if vehicle.loaded() {
            self.say("Unload it before packing it up".into());
            return true;
        }
        if survival && vehicle.health < vehicle.kind.strength() {
            self.say("Mend it with planks before packing it up".into());
            return true;
        }
        vehicle.knocks += 1;
        vehicle.knock_time = 2.0;
        if vehicle.knocks < 3 {
            return true;
        }
        let gone = self.vehicles.remove(index);
        if let Some(riding) = &mut self.riding
            && *riding > index
        {
            *riding -= 1;
        }
        if gone.ox {
            self.mobs.list.push(mobs::Mob::new(mobs::Kind::Cow, gone.position + gone.forward() * 1.8));
        }
        if survival {
            self.drops.spawn((gone.position + Vec3::Y * 0.5).floor().as_ivec3(), gone.kind.item());
        }
        true
    }

    /// Right button pressed on or for a vehicle. False if it was not.
    pub(super) fn use_vehicle(&mut self, terrain: &impl Terrain) -> bool {
        if let Some((index, _)) = self.facing(terrain) {
            let vehicle = &self.vehicles[index];
            let damaged = vehicle.health < vehicle.kind.strength();
            if self.inventory.selected_block() == Some(Block::Planks) && damaged {
                let vehicle = &mut self.vehicles[index];
                vehicle.health = (vehicle.health + PATCH).min(vehicle.kind.strength());
                if self.mode == Mode::Survival {
                    self.inventory.use_selected();
                }
                self.cues.push((Cue::Place(Block::Planks), None));
            } else if self.sneaking {
                self.hold_open = Some(index);
                self.open_hold = true;
            } else if !self.hitch(index) && self.riding.is_none() {
                self.riding = Some(index);
                self.player.flying = false;
                self.lower_weapon();
                self.cues.push((Cue::Place(Block::Planks), None));
                self.say("W and S drive, A and D steer, Shift gets off".into());
            }
            return true;
        }
        let Some(kind) = self.inventory.selected_block().and_then(Craft::of) else { return false };
        self.launch_vehicle(kind, terrain);
        true
    }

    /// Puts the nearest cow to a cart that has none.
    fn hitch(&mut self, index: usize) -> bool {
        let cart = &self.vehicles[index];
        if cart.kind != Craft::Cart || cart.ox {
            return false;
        }
        let at = cart.position;
        let cow = self
            .mobs
            .list
            .iter()
            .enumerate()
            .filter(|(_, m)| m.kind == mobs::Kind::Cow && m.dying.is_none())
            .map(|(i, m)| (i, m.position.distance(at)))
            .filter(|&(_, d)| d < HITCH_REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((cow, _)) = cow else { return false };
        self.mobs.list.remove(cow);
        self.vehicles[index].ox = true;
        self.cues.push((Cue::Call(mobs::Kind::Cow), Some(at)));
        self.say("The cow is hitched. Load tall grass to feed it".into());
        true
    }

    /// Sets a cart on the ground or a boat on water or ground.
    fn launch_vehicle(&mut self, kind: Craft, terrain: &impl Terrain) {
        let stop = |b: Block| b.is_solid() || kind == Craft::Boat && b.is_water();
        let (eye, look) = (self.player.eye(), self.player.look_direction());
        let Some(hit) = raycast_until(eye, look, REACH, terrain, stop) else { return };
        let above = hit.block + IVec3::Y;
        let position = above.as_vec3() + Vec3::new(0.5, 0.02, 0.5);
        let (half, height) = kind.size();
        let lo = (position - Vec3::new(half, 0.0, half)).floor().as_ivec3();
        let hi = (position + Vec3::new(half, height, half)).floor().as_ivec3();
        let blocked = (lo.y..=hi.y)
            .any(|y| (lo.z..=hi.z).any(|z| (lo.x..=hi.x).any(|x| terrain.block(IVec3::new(x, y, z)).is_solid())));
        if blocked {
            self.say("No room for it there".into());
            return;
        }
        self.vehicles.push(Vehicle::new(kind, position, self.player.yaw));
        if self.mode == Mode::Survival {
            self.inventory.use_selected();
        }
        self.cues.push((Cue::Place(Block::Planks), None));
        self.start_swing();
    }

    /// One mouthful for the cow, from the hold first and then the pack.
    fn feed_ox(&mut self, index: usize) -> bool {
        let hold = &mut self.vehicles[index].cargo;
        for slot in hold.iter_mut() {
            if let Some(stack) = slot
                && FODDER.contains(&stack.block)
            {
                stack.count -= 1;
                if stack.count == 0 {
                    *slot = None;
                }
                return true;
            }
        }
        let carried = FODDER.into_iter().find(|&b| self.inventory.count(b) > 0);
        carried.inspect(|&b| self.inventory.remove(b, 1)).is_some()
    }

    /// Moves every cart and boat, the ridden one as the keys ask.
    pub(super) fn roll_vehicles(&mut self, input: Input, dt: f32, terrain: &impl Terrain) {
        let mud = matches!(self.air.weather, Weather::Rain | Weather::Storm) && self.air.rain > 0.5;
        let survival = self.mode == Mode::Survival;
        let axis = |plus: bool, minus: bool| (plus as i32 - minus as i32) as f32;
        for index in 0..self.vehicles.len() {
            let ridden = self.riding == Some(index);
            let vehicle = &mut self.vehicles[index];
            vehicle.knock_time = (vehicle.knock_time - dt).max(0.0);
            if vehicle.knock_time == 0.0 {
                vehicle.knocks = 0;
            }
            if !terrain.loaded(vehicle.position.floor().as_ivec3()) {
                continue;
            }
            let (throttle, turn) =
                if ridden { (axis(input.forward, input.back), axis(input.right, input.left)) } else { (0.0, 0.0) };
            let mut hungry = false;
            if ridden && vehicle.ox && survival && throttle != 0.0 && vehicle.fodder <= 0.0 {
                if self.feed_ox(index) {
                    self.vehicles[index].fodder = FODDER_REACH;
                } else {
                    hungry = true;
                    if self.note.is_none() {
                        self.say("The cow is hungry: it needs tall grass or greens".into());
                    }
                }
            }
            let vehicle = &mut self.vehicles[index];
            let top = vehicle.top_speed(terrain, mud, hungry);
            let yaw = vehicle.yaw;
            let moved = vehicle.drive(throttle, turn, top, dt, terrain);
            if ridden {
                vehicle.fodder = (vehicle.fodder - moved).max(0.0);
                // The rider's view swings round with it.
                self.player.yaw = (self.player.yaw + vehicle.yaw - yaw).rem_euclid(std::f32::consts::TAU);
                self.seat_rider(index);
            }
        }
    }

    fn seat_rider(&mut self, index: usize) {
        let vehicle = &self.vehicles[index];
        let pitch = self.player.pitch;
        // Teleported, so the ride never counts as a fall.
        self.player.teleport(vehicle.position + Vec3::Y * (vehicle.kind.seat() - 0.6));
        self.player.pitch = pitch;
    }

    /// Steps off beside the vehicle, onto dry ground if there is any near.
    pub(super) fn dismount(&mut self, terrain: &impl Terrain) {
        let Some(index) = self.riding.take() else { return };
        let Some(vehicle) = self.vehicles.get(index) else { return };
        let (at, forward) = (vehicle.position, vehicle.forward());
        let side = Vec3::new(-forward.z, 0.0, forward.x);
        let block = |p: IVec3| terrain.block(p);
        let free = |p: Vec3| !Player::collides(p, &block);
        let spot = [1.4, 2.2, 3.0]
            .into_iter()
            .flat_map(|far| [-side, side, -forward, forward].map(|d| at + d * far))
            .flat_map(|p| [1.0, 0.0, -1.0].map(|up| Vec3::new(p.x, p.y.floor() + up + 0.02, p.z)))
            .find(|&p| free(p) && terrain.block((p - Vec3::Y * 0.1).floor().as_ivec3()).is_solid());
        let (_, height) = vehicle.kind.size();
        self.player.teleport(spot.unwrap_or(at + Vec3::Y * height));
    }

    /// The stack in a pack slot, or past those in the open hold.
    pub fn stack(&self, slot: usize) -> Option<Stack> {
        match slot.checked_sub(SLOTS) {
            None => self.inventory.slots[slot],
            Some(i) => self.hold_open.and_then(|v| self.vehicles.get(v)).and_then(|v| v.cargo[i]),
        }
    }

    pub(super) fn stack_mut(&mut self, slot: usize) -> Option<&mut Option<Stack>> {
        match slot.checked_sub(SLOTS) {
            None => self.inventory.slots.get_mut(slot),
            Some(i) => {
                let vehicle = self.vehicles.get_mut(self.hold_open?)?;
                vehicle.cargo[..vehicle.kind.holds()].get_mut(i)
            }
        }
    }

    /// Drags between pack and hold: like stacks merge, others change places.
    pub(super) fn move_stack(&mut self, from: usize, to: usize) {
        if from < SLOTS && to < SLOTS {
            self.inventory.move_slot(from, to);
            return;
        }
        if from == to || self.stack_mut(to).is_none() {
            return;
        }
        let (Some(a), b) = (self.stack(from), self.stack(to)) else { return };
        let (left, right) = match b {
            Some(b) if b.block == a.block && b.count + a.count <= 999 => {
                (None, Some(Stack { block: a.block, count: a.count + b.count }))
            }
            _ => (b, Some(a)),
        };
        if let Some(slot) = self.stack_mut(from) {
            *slot = left;
        }
        if let Some(slot) = self.stack_mut(to) {
            *slot = right;
        }
    }
}
