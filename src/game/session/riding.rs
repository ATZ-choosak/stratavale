//! Building, driving, loading and mending carts and boats.

use super::village;
use super::*;
use crate::game::terrain::raycast_until;
use crate::game::vehicles::{self, Craft, FODDER_REACH, FUEL_SECONDS, SplashKind, Vehicle};

/// How near a cow must be to be put to the cart.
const HITCH_REACH: f32 = 6.0;
/// Planks mend this much.
const PATCH: f32 = 6.0;
/// How far the lift rises.
const LIFT_REACH: i32 = 4;
/// Higher than this is up among the peaks.
const MOUNTAIN_HEIGHT: f32 = 100.0;
/// How far off a colony can be made out.
const SIGHT: f32 = 320.0;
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
            self.say("To change it, set a build lift near and right click the lift".into());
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
            } else if self.seat_at(index).is_some_and(|seat| self.passenger_seat(index, seat)) {
                return true;
            } else if self.riding.is_none() && self.driver(index).is_some() {
                self.join_ride(index);
            } else if !self.hitch(index) && self.riding.is_none() {
                self.riding = Some(index);
                self.passenger = None;
                self.player.flying = false;
                self.lower_weapon();
                self.cues.push((Cue::Place(Block::Planks), None));
                self.say("W and S drive, A and D steer, Shift gets off".into());
                if self.vehicles[index].kind == Craft::Balloon {
                    self.say("Space climbs, Shift sinks, WASD steer. The burner burns coal".into());
                }
                if self.vehicles[index].motorised() && self.mode == Mode::Survival {
                    self.say("W and S drive, A and D steer. The engine burns coal".into());
                }
                let machine = &self.vehicles[index];
                if machine.kind == Craft::Built && !vehicles::steerable(machine) {
                    self.say("No steering: set a lift and link the driver's seat to a pivot".into());
                }
            }
            return true;
        }
        let Some(kind) = self.inventory.selected_block().and_then(Craft::of) else { return false };
        self.launch_vehicle(kind, terrain);
        true
    }

    /// Which player drives a vehicle, if anyone.
    fn driver(&self, index: usize) -> Option<usize> {
        if self.riding == Some(index) && self.passenger.is_none() {
            return Some(0);
        }
        self.guests.iter().position(|g| g.riding == Some(index) && g.passenger.is_none()).map(|i| i + 1)
    }

    /// Gets in behind whoever drives, if there is room.
    fn join_ride(&mut self, index: usize) {
        let built = self.vehicles[index].kind == Craft::Built;
        if built || self.guests.iter().any(|g| g.riding == Some(index) && g.passenger.is_some()) {
            self.say("There is no room left on it".into());
            return;
        }
        self.riding = Some(index);
        self.passenger = Some(0);
        self.player.flying = false;
        self.lower_weapon();
        self.say("Riding along. Shift gets off".into());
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
        self.everyone(|s| {
            match s.riding {
                Some(riding) if riding == index => (s.riding, s.passenger) = (None, None),
                Some(riding) if riding > index => s.riding = Some(riding - 1),
                _ => {}
            }
            // Its hold is no longer there to look into.
            if matches!(s.hold_open, Some(Hold::Vehicle(_))) {
                s.hold_open = None;
            }
        });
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

    /// The passenger seat of a machine under the crosshair.
    fn seat_at(&self, index: usize) -> Option<usize> {
        let machine = self.vehicles.get(index).filter(|v| v.kind == Craft::Built)?;
        let part = machine.part_hit(self.player.eye(), self.player.look_direction())?;
        (machine.parts[part].block.base() == Block::PassengerSeat).then_some(part)
    }

    /// Right click on a passenger seat: sit in it, or crouching, put the
    /// nearest animal there or let it off.
    fn passenger_seat(&mut self, index: usize, seat: usize) -> bool {
        let machine = &self.vehicles[index];
        let taken = machine.riders.iter().position(|&(s, _)| usize::from(s) == seat);
        let at = machine.part_point(seat);
        if self.guests.iter().any(|g| g.riding == Some(index) && g.passenger == Some(seat)) {
            self.say("That seat is taken".into());
            return true;
        }
        if let Some(rider) = taken {
            if self.sneaking {
                let (_, kind) = self.vehicles[index].riders.remove(rider);
                let beside = at + Vec3::new(1.2, 0.2, 1.2);
                self.mobs.list.push(mobs::Mob::new(kind, beside));
            } else {
                self.say("That seat is taken: crouch and click to let it off".into());
            }
            return true;
        }
        if self.sneaking {
            let fits = |m: &mobs::Mob| m.dying.is_none() && m.kind != mobs::Kind::Bear && !m.kind.is_swimmer();
            let animals = self.mobs.list.iter().enumerate().filter(|(_, m)| fits(m));
            let near = animals.map(|(i, m)| (i, m.position.distance(at))).filter(|&(_, d)| d < HITCH_REACH);
            let Some((animal, _)) = near.min_by(|a, b| a.1.total_cmp(&b.1)) else {
                self.say("No animal near to sit there".into());
                return true;
            };
            let kind = self.mobs.list.remove(animal).kind;
            self.vehicles[index].riders.push((seat as u16, kind));
            self.cues.push((Cue::Call(kind), Some(at)));
        } else if self.riding.is_none() {
            self.riding = Some(index);
            self.passenger = Some(seat);
            self.player.flying = false;
            self.lower_weapon();
            self.say("Riding along. Shift gets off".into());
        }
        true
    }

    /// Right button on a lift, with a wrench or an empty hand: crouching
    /// lowers it, otherwise it takes back a machine parked near a bare one, or
    /// rises. False if the hand is full.
    pub(super) fn use_lift(&mut self, clicked: IVec3, terrain: &mut impl Terrain) -> bool {
        let held = self.inventory.selected_block();
        if held.is_some_and(|b| b != Block::Wrench) {
            return false;
        }
        // The table is at the top of its column.
        let mut lift = clicked;
        while terrain.block(lift) == Block::LiftPost {
            lift += IVec3::Y;
        }
        if terrain.block(lift) != Block::BuildLift {
            return false;
        }
        let bare = terrain.block(lift + IVec3::Y) == Block::Air;
        let near = |v: &Vehicle| v.kind == Craft::Built && v.position.distance(lift.as_vec3()) < 14.0;
        if !self.sneaking
            && bare
            && let Some(index) = self.vehicles.iter().position(near)
        {
            self.take_back(index, lift, terrain);
        } else {
            self.shift_lift(lift, if self.sneaking { -1 } else { 1 }, terrain);
        }
        self.start_swing();
        true
    }

    /// Sets a parked machine back on the lift as blocks.
    fn take_back(&mut self, index: usize, lift: IVec3, terrain: &mut impl Terrain) {
        let Some(pieces) = vehicles::take_apart(&self.vehicles[index], lift, terrain)
            .filter(|p| !p.cells.iter().any(|&(c, _)| self.crowded(c)))
        else {
            self.say("No room over the lift to set it down".into());
            return;
        };
        terrain.set_blocks(&pieces.cells);
        for &(c, _) in &pieces.cells {
            self.fluids.wake(c, terrain);
        }
        self.links.extend(pieces.links);
        let gone = self.forget_vehicle(index);
        for (_, kind) in gone.riders {
            self.mobs.list.push(mobs::Mob::new(kind, lift.as_vec3() + Vec3::new(2.5, 1.0, 0.5)));
        }
        self.cues.push((Cue::Place(Block::Anvil), Some(lift.as_vec3() + Vec3::splat(0.5))));
    }

    /// Moves the lift, and all that stands on it, one block up or down.
    fn shift_lift(&mut self, lift: IVec3, way: i32, terrain: &mut impl Terrain) {
        let step = IVec3::Y * way;
        let below = terrain.block(lift - IVec3::Y);
        let mut height = 0;
        while terrain.block(lift - IVec3::Y * (height + 1)) == Block::LiftPost {
            height += 1;
        }
        if way < 0 && below != Block::LiftPost {
            self.say("The lift is all the way down".into());
            return;
        }
        if way > 0 && height >= LIFT_REACH {
            self.say("The lift is all the way up".into());
            return;
        }
        let mut moving = vehicles::structure(lift, terrain).unwrap_or_default();
        moving.push(lift);
        let free = |c: IVec3| moving.contains(&c) || terrain.block(c) == Block::Air || way < 0 && c == lift - IVec3::Y;
        if moving.iter().any(|&c| !free(c + step) || (c + step).y >= HEIGHT || self.crowded(c + step)) {
            self.say("Something is in the way of the lift".into());
            return;
        }
        let mut changes: Vec<(IVec3, Block)> = moving.iter().map(|&c| (c, Block::Air)).collect();
        if way > 0 {
            changes.push((lift, Block::LiftPost));
        } else {
            changes.push((lift - IVec3::Y, Block::Air));
        }
        changes.extend(moving.iter().map(|&c| (c + step, terrain.block(c))));
        terrain.set_blocks(&changes);
        // Chests and couplings go up with their blocks.
        let moved = |c: IVec3| if moving.contains(&c) { c + step } else { c };
        for (from, to) in &mut self.links {
            (*from, *to) = (moved(*from), moved(*to));
        }
        let chests: Vec<_> = moving.iter().filter_map(|&c| Some((c + step, self.chests.remove(&c)?))).collect();
        self.chests.extend(chests);
        self.wiring = None;
        self.cues.push((Cue::Place(Block::Anvil), Some(lift.as_vec3() + Vec3::splat(0.5))));
    }

    /// Breaks a lift or its post: what was built on it becomes a machine and
    /// drops to the ground.
    pub(super) fn break_lift(&mut self, broken: IVec3, terrain: &mut impl Terrain) -> bool {
        // The column runs from the lowest post up to the table.
        let (mut low, mut top) = (broken, broken);
        while terrain.block(low - IVec3::Y) == Block::LiftPost {
            low -= IVec3::Y;
        }
        while terrain.block(top) == Block::LiftPost {
            top += IVec3::Y;
        }
        if terrain.block(top) != Block::BuildLift {
            top -= IVec3::Y;
        }
        let built = vehicles::assemble(top, &self.links, terrain);
        let column: Vec<(IVec3, Block)> = (low.y..=top.y).map(|y| (broken.with_y(y), Block::Air)).collect();
        terrain.set_blocks(&column);
        match built {
            Ok((machine, cells)) => {
                let chests = cells.iter().any(|&c| terrain.block(c).base() == Block::Chest && !self.clear_chest(c));
                if chests {
                    self.say("The chests must be empty before it can drive".into());
                } else {
                    let air: Vec<_> = cells.iter().map(|&c| (c, Block::Air)).collect();
                    terrain.set_blocks(&air);
                    for &c in &cells {
                        self.fluids.wake(c, terrain);
                    }
                    self.links.retain(|(a, b)| !cells.contains(a) && !cells.contains(b));
                    self.vehicles.push(machine);
                    self.say("Down it comes: right click the seat to drive".into());
                }
            }
            Err(why) if terrain.block(top + IVec3::Y) != Block::Air => self.say(why.into()),
            Err(_) => {}
        }
        if self.mode == Mode::Survival {
            self.drops.spawn(broken, Block::BuildLift);
        }
        self.broken.push((broken, Block::BuildLift));
        self.cues.push((Cue::Break(Block::Anvil), Some(broken.as_vec3() + Vec3::splat(0.5))));
        true
    }

    /// Right button with the wrench: pick an engine or the driver's seat, then
    /// what it is to work. Clicking a coupled pair again uncouples it.
    pub(super) fn wire(&mut self, at: IVec3, terrain: &impl Terrain) -> bool {
        if self.inventory.selected_block() != Some(Block::Wrench) {
            return false;
        }
        let block = terrain.block(at);
        let source = block.engine_power().is_some() || block.base() == Block::DriverSeat;
        if source {
            self.wiring = (self.wiring != Some(at)).then_some(at);
            self.say(match self.wiring {
                None => "Put down".into(),
                Some(_) if block.base() == Block::DriverSeat => "Now click the steering pivots".into(),
                Some(_) => "Now click the wheels or screws it turns".into(),
            });
            return true;
        }
        let Some(from) = self.wiring.filter(|&f| terrain.block(f) != Block::Air) else {
            return matches!(block.base(), Block::DriveWheel | Block::Propeller | Block::Pivot);
        };
        let driver = terrain.block(from).base() == Block::DriverSeat;
        let fits = match block.base() {
            Block::Pivot => driver,
            Block::DriveWheel | Block::Propeller => !driver,
            _ => return false,
        };
        if !fits {
            self.say(if driver { "A seat works pivots" } else { "An engine turns wheels and screws" }.into());
        } else if let Some(i) = self.links.iter().position(|&l| l == (from, at)) {
            self.links.remove(i);
            self.say("Uncoupled".into());
        } else {
            self.links.push((from, at));
            self.say("Coupled".into());
        }
        self.cues.push((Cue::Place(Block::Anvil), Some(at.as_vec3() + Vec3::splat(0.5))));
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

    /// Moves every vehicle, the ridden ones as the keys ask.
    pub(super) fn roll_vehicles(&mut self, dt: f32, terrain: &impl Terrain) {
        self.chug_wait -= dt;
        self.follow_water(dt, terrain);
        self.everyone(|s| s.ride_turn = 0.0);
        for index in 0..self.vehicles.len() {
            let yaw = self.vehicles[index].yaw;
            let driver = self.driver(index);
            // Fuel and fodder come out of the driver's pack.
            self.as_player(driver.unwrap_or(0), |s| s.roll(index, driver.is_some(), dt, terrain));
            self.everyone(|s| {
                if s.riding == Some(index) {
                    s.ride_along(s.vehicles[index].yaw - yaw);
                }
            });
        }
    }

    fn roll(&mut self, index: usize, ridden: bool, dt: f32, terrain: &impl Terrain) {
        let input = if self.nap.is_some() { Input::default() } else { self.keys };
        let mud = matches!(self.air.weather, Weather::Rain | Weather::Storm) && self.air.rain > 0.5;
        let survival = self.mode == Mode::Survival;
        let axis = |plus: bool, minus: bool| (plus as i32 - minus as i32) as f32;
        {
            let vehicle = &mut self.vehicles[index];
            vehicle.knock_time = (vehicle.knock_time - dt).max(0.0);
            if vehicle.knock_time == 0.0 {
                vehicle.knocks = 0;
            }
            if !terrain.loaded(vehicle.position.floor().as_ivec3()) {
                return;
            }
            if vehicle.kind == Craft::Balloon {
                let ask = (input.jump as i32 - input.descend as i32) as f32;
                vehicle.burner = ridden.then_some(ask);
                // The flame burns to climb, and lower to stay up.
                let burn = match vehicle.burner {
                    Some(ask) if ask > 0.0 => 2.0,
                    Some(0.0) if vehicle.aloft() => 1.0,
                    _ => 0.0,
                };
                if burn > 0.0 && vehicle.fuel <= 0.0 {
                    if !survival || self.burn_one(index, &[Block::CoalOre]) {
                        self.vehicles[index].fuel = FUEL_SECONDS;
                    } else if self.note.is_none() {
                        self.say("Out of fuel: the burner needs coal".into());
                    }
                }
                let vehicle = &mut self.vehicles[index];
                vehicle.fuel = (vehicle.fuel - burn * dt).max(0.0);
            }
            let vehicle = &mut self.vehicles[index];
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
            let splashed = self.splashes.len();
            let moved = vehicle.drive(throttle, turn, top, dt, terrain, &mut self.splashes);
            if throttle != 0.0 && vehicle.kind != Craft::Balloon {
                vehicle.fuel = (vehicle.fuel - dt).max(0.0);
            }
            let at = vehicle.position;
            let engine = vehicle.revs > 0.5;
            // One sound for the pair of oars, and one for a hull slapping down.
            let new = &self.splashes[splashed..];
            for splash in new {
                self.ripples.splash(splash);
            }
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
            let vehicle = &mut self.vehicles[index];
            if vehicle.kind.is_boat() {
                let (half, _) = vehicle.size();
                let (from, to) = (vehicle.last_position(), vehicle.position);
                self.ripples.displace(from, to, vehicle.yaw, half * 1.7, half);
                vehicle.ride(&self.ripples, dt);
            }
            if ridden {
                vehicle.fodder = (vehicle.fodder - moved).max(0.0);
            }
        }
    }

    /// Keeps the wave square on the water the player is at, and moves it on.
    pub(super) fn follow_water(&mut self, dt: f32, terrain: &impl Terrain) {
        let player = self.player.position;
        let near = self.vehicles.iter().filter(|v| v.kind.is_boat() && v.position.distance(player) < 24.0);
        let boat =
            near.min_by(|a, b| a.position.distance_squared(player).total_cmp(&b.position.distance_squared(player)));
        let at = boat.map_or(player, |v| v.position);
        if let Some(level) = vehicles::surface_at(at + Vec3::Y * 0.15, terrain) {
            self.ripples.follow(player, level, dt, terrain);
            // Someone swimming stirs it too.
            let moving = self.player.velocity.with_y(0.0).length();
            if self.riding.is_none() && moving > 1.0 && (player.y - level).abs() < 1.2 {
                let ahead = self.player.velocity.with_y(0.0) * dt;
                self.ripples.displace(player - ahead, player, self.player.yaw, 0.45, 0.45);
            }
        }
        self.ripples.step();
    }

    pub(super) fn seat_rider(&mut self, index: usize) {
        let vehicle = &self.vehicles[index];
        let seat = self.passenger.map_or_else(|| vehicle.seat_point(), |p| vehicle.passenger_point(p));
        let pitch = self.player.pitch;
        // Teleported, so the ride never counts as a fall.
        self.player.teleport(seat - Vec3::Y * 0.6);
        self.player.pitch = pitch;
    }

    /// From a balloon the country round lies open.
    pub(super) fn look_out(&mut self, dt: f32, terrain: &impl Terrain) {
        self.spot_wait -= dt;
        let Some(balloon) = self.riding.and_then(|i| self.vehicles.get(i)).filter(|v| v.aloft()) else { return };
        let at = balloon.position;
        if at.y >= MOUNTAIN_HEIGHT {
            self.notice(GameEvent::AboveMountains);
        }
        if self.spot_wait > 0.0 {
            return;
        }
        self.spot_wait = 4.0;
        let far = |p: IVec3| (p.as_vec3() - at).with_y(0.0).length();
        let nearest = terrain
            .villages(at.x as i32, at.z as i32, SIGHT as i32)
            .into_iter()
            .filter(|v| (40.0..SIGHT).contains(&far(v.centre)))
            .min_by(|a, b| far(a.centre).total_cmp(&far(b.centre)));
        if let Some(village) = nearest
            && self.spotted != Some(village.cell)
        {
            self.spotted = Some(village.cell);
            self.say(format!("From up here: a colony {}", village::bearing(at, village.centre)));
        }
    }
    /// Steps off beside the vehicle, onto dry ground if there is any near.
    pub(super) fn dismount(&mut self, terrain: &impl Terrain) {
        let Some(index) = self.riding.take() else { return };
        self.jumps += 1;
        self.passenger = None;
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
