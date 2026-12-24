//! Building, driving, loading and mending carts and boats.

use super::*;
use crate::game::terrain::raycast_until;
use crate::game::vehicles::{self, Craft, FODDER_REACH, FUEL_SECONDS, SplashKind, Vehicle};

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
        if self.vehicles[index].kind == Craft::Built {
            self.say("Right click a build lift to take it apart".into());
            return true;
        }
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
        let gone = self.forget_vehicle(index);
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
            } else if self.sneaking && vehicle.kind.holds() > 0 {
                self.hold_open = Some(Hold::Vehicle(index));
                self.open_hold = true;
            } else if !self.hitch(index) && self.riding.is_none() {
                self.riding = Some(index);
                self.player.flying = false;
                self.lower_weapon();
                self.cues.push((Cue::Place(Block::Planks), None));
                self.say("W and S drive, A and D steer, Shift gets off".into());
                if self.vehicles[index].motorised() && self.mode == Mode::Survival {
                    self.say("W and S drive, A and D steer. The engine burns coal".into());
                }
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

    /// Takes a vehicle out of the world, keeping the rider on the right one.
    fn forget_vehicle(&mut self, index: usize) -> Vehicle {
        let gone = self.vehicles.remove(index);
        match self.riding {
            Some(riding) if riding == index => self.riding = None,
            Some(riding) if riding > index => self.riding = Some(riding - 1),
            _ => {}
        }
        // Its hold is no longer there to look into.
        self.hold_open = None;
        gone
    }

    /// Sets a cart on the ground or a boat on water or ground.
    fn launch_vehicle(&mut self, kind: Craft, terrain: &impl Terrain) {
        let stop = |b: Block| b.is_solid() || kind.is_boat() && b.is_water();
        let (eye, look) = (self.player.eye(), self.player.look_direction());
        let Some(hit) = raycast_until(eye, look, REACH, terrain, stop) else { return };
        let above = hit.block + IVec3::Y;
        let position = above.as_vec3() + Vec3::new(0.5, 0.02, 0.5);
        let vehicle = Vehicle::new(kind, position, self.player.yaw);
        let (half, height) = vehicle.size();
        let lo = (position - Vec3::new(half, 0.0, half)).floor().as_ivec3();
        let hi = (position + Vec3::new(half, height, half)).floor().as_ivec3();
        let blocked = (lo.y..=hi.y)
            .any(|y| (lo.z..=hi.z).any(|z| (lo.x..=hi.x).any(|x| terrain.block(IVec3::new(x, y, z)).is_solid())));
        if blocked {
            self.say("No room for it there".into());
            return;
        }
        self.vehicles.push(vehicle);
        if self.mode == Mode::Survival {
            self.inventory.use_selected();
        }
        self.cues.push((Cue::Place(Block::Planks), None));
        self.start_swing();
    }

    /// Right button on a build lift: drives off what stands on it, or sets a
    /// machine near by back on it. False if there is nothing to do either way.
    pub(super) fn use_lift(&mut self, lift: IVec3, terrain: &mut impl Terrain) -> bool {
        match vehicles::assemble(lift, self.player.yaw, terrain) {
            Ok((machine, cells)) => {
                if cells.iter().any(|&c| terrain.block(c) == Block::Chest && !self.clear_chest(c)) {
                    self.say("Empty the chests first".into());
                    return true;
                }
                let air: Vec<_> = cells.iter().map(|&c| (c, Block::Air)).collect();
                terrain.set_blocks(&air);
                for &c in &cells {
                    self.fluids.wake(c, terrain);
                }
                self.vehicles.push(machine);
                self.say("Ready: right click it to take the seat. The front is where you face".into());
            }
            // Nothing is built on it: take back what is parked near.
            Err(_) if terrain.block(lift + IVec3::Y) == Block::Air => {
                let near = |v: &Vehicle| v.kind == Craft::Built && v.position.distance(lift.as_vec3()) < 14.0;
                let Some(index) = self.vehicles.iter().position(near) else { return false };
                let Some(cells) = vehicles::take_apart(&self.vehicles[index], lift, terrain)
                    .filter(|cells| !cells.iter().any(|&(c, _)| self.player.overlaps(c)))
                else {
                    self.say("No room over the lift to set it down".into());
                    return true;
                };
                terrain.set_blocks(&cells);
                for &(c, _) in &cells {
                    self.fluids.wake(c, terrain);
                }
                self.forget_vehicle(index);
            }
            Err(why) => {
                self.say(why.into());
                return true;
            }
        }
        self.cues.push((Cue::Place(Block::Anvil), Some(lift.as_vec3() + Vec3::splat(0.5))));
        self.start_swing();
        true
    }

    /// Hatches the egg in hand where the crosshair rests. False without one.
    pub(super) fn hatch(&mut self, terrain: &impl Terrain) -> bool {
        let Some(kind) = self.inventory.selected_block().and_then(mobs::Kind::of_egg) else { return false };
        let stop = |b: Block| b.is_targetable() || b.is_water();
        let (eye, look) = (self.player.eye(), self.player.look_direction());
        let Some(hit) = raycast_until(eye, look, REACH + 3.0, terrain, stop) else { return true };
        // A fish goes into the water, the rest stand on what was pointed at.
        let spot = if terrain.block(hit.block).is_water() { hit.block } else { hit.before };
        let mut mob = mobs::Mob::new(kind, spot.as_vec3() + Vec3::new(0.5, 0.05, 0.5));
        mob.yaw = self.player.yaw + std::f32::consts::PI;
        mob.heading = mob.yaw;
        self.mobs.list.push(mob);
        if self.mode == Mode::Survival {
            self.inventory.use_selected();
        }
        self.cues.push((Cue::Call(kind), Some(spot.as_vec3())));
        self.start_swing();
        true
    }

    /// Uses up one of `wanted`, from the hold first and then the pack.
    fn burn_one(&mut self, index: usize, wanted: &[Block]) -> bool {
        let hold = &mut self.vehicles[index].cargo;
        for slot in hold.iter_mut() {
            if let Some(stack) = slot
                && wanted.contains(&stack.block)
            {
                stack.count -= 1;
                if stack.count == 0 {
                    *slot = None;
                }
                return true;
            }
        }
        let carried = wanted.iter().copied().find(|&b| self.inventory.count(b) > 0);
        carried.inspect(|&b| self.inventory.remove(b, 1)).is_some()
    }

    /// Moves every vehicle, the ridden one as the keys ask.
    pub(super) fn roll_vehicles(&mut self, input: Input, dt: f32, terrain: &impl Terrain) {
        let mud = matches!(self.air.weather, Weather::Rain | Weather::Storm) && self.air.rain > 0.5;
        let survival = self.mode == Mode::Survival;
        let axis = |plus: bool, minus: bool| (plus as i32 - minus as i32) as f32;
        self.chug_wait -= dt;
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
                if self.burn_one(index, &FODDER) {
                    self.vehicles[index].fodder = FODDER_REACH;
                } else {
                    hungry = true;
                    if self.note.is_none() {
                        self.say("The cow is hungry: it needs tall grass or greens".into());
                    }
                }
            }
            let vehicle = &self.vehicles[index];
            if vehicle.motorised() && throttle != 0.0 && vehicle.fuel <= 0.0 {
                if !survival || self.burn_one(index, &[Block::CoalOre]) {
                    self.vehicles[index].fuel = FUEL_SECONDS;
                } else if self.note.is_none() {
                    self.say("Out of fuel: the engine burns coal".into());
                }
            }
            let vehicle = &mut self.vehicles[index];
            let top = vehicle.top_speed(terrain, mud, hungry);
            let yaw = vehicle.yaw;
            let splashed = self.splashes.len();
            let moved = vehicle.drive(throttle, turn, top, dt, terrain, &mut self.splashes);
            if throttle != 0.0 {
                vehicle.fuel = (vehicle.fuel - dt).max(0.0);
            }
            let at = vehicle.position;
            let engine = vehicle.revs > 0.5;
            // One sound for the pair of oars, and one for a hull slapping down.
            let new = &self.splashes[splashed..];
            if new.iter().any(|s| s.kind == SplashKind::Oar) {
                self.cues.push((Cue::Stroke, Some(at)));
            }
            if new.iter().any(|s| s.kind == SplashKind::Plunge) {
                self.cues.push((Cue::Splash, Some(at)));
            }
            if engine && self.chug_wait <= 0.0 {
                self.chug_wait = 0.16;
                self.cues.push((Cue::Chug, Some(at)));
            }
            if ridden {
                let vehicle = &mut self.vehicles[index];
                vehicle.fodder = (vehicle.fodder - moved).max(0.0);
                // The rider's view swings round with it.
                self.player.yaw = (self.player.yaw + vehicle.yaw - yaw).rem_euclid(std::f32::consts::TAU);
                self.seat_rider(index);
            }
        }
    }

    fn seat_rider(&mut self, index: usize) {
        let seat = self.vehicles[index].seat_point();
        let pitch = self.player.pitch;
        // Teleported, so the ride never counts as a fall.
        self.player.teleport(seat - Vec3::Y * 0.6);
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
        let (half, height) = vehicle.size();
        let spot = [0.8, 1.6, 2.4]
            .into_iter()
            .flat_map(|far| [-side, side, -forward, forward].map(|d| at + d * (half + far)))
            .flat_map(|p| [1.0, 0.0, -1.0].map(|up| Vec3::new(p.x, p.y.floor() + up + 0.02, p.z)))
            .find(|&p| free(p) && terrain.block((p - Vec3::Y * 0.1).floor().as_ivec3()).is_solid());
        self.player.teleport(spot.unwrap_or(at + Vec3::Y * height));
    }
}
