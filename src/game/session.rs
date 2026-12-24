//! One player in one world: moving, breaking, placing and fighting.

use glam::{IVec3, Vec3};

use super::climate::{self, Air, Surroundings};
use super::command::{Action, Command, PlayerId};
use super::craft::{RECIPES, Stations};
use super::cue::{Cue, Heard};
use super::drops::Drops;
use super::mobs::{self, Mobs};
use super::player::{Input, Player};
use super::progress::{GameEvent, Progress};
use super::terrain::raycast_until;
use super::{FELT, HUNGRY, Hit, Inventory, MAX_FOOD, Mode, Stack, Terrain, Vitals, raycast};
use crate::noise;
use crate::world::block::{Block, Fluid, Tool};
use crate::world::chunk::HEIGHT;
use crate::world::fluid::Fluids;
use crate::world::supported;

const REACH: f32 = 5.5;
/// Delay between repeated actions while a mouse button is held.
const REPEAT: f32 = 0.22;
/// Seconds one swing of the hand takes.
const SWING_SECONDS: f32 = 0.34;
/// Seconds to raise the hand with a newly chosen item.
const EQUIP_SECONDS: f32 = 0.22;
/// Delay between blows on an animal.
const STRIKE: f32 = 0.45;
/// Seconds of holding the button to finish a piece of meat.
const EAT_SECONDS: f32 = 1.3;

/// Mouse buttons held this frame.
#[derive(Default, Clone, Copy)]
pub struct Buttons {
    pub attack: bool,
    pub place: bool,
}

/// One game in progress.
pub struct Session {
    pub id: PlayerId,
    pub mode: Mode,
    pub progress: Progress,
    /// Smelting left in the last lump of coal.
    pub heat: u32,
    /// Stations in reach, as of the last `survey`.
    pub stations: Stations,
    /// A station was right-clicked and wants its screen opened.
    pub open_station: bool,
    /// Holding the crouch key places blocks on stations instead of using them.
    sneaking: bool,
    /// Whether the place button was already down last step.
    placing_held: bool,
    night: bool,
    pub player: Player,
    pub inventory: Inventory,
    pub vitals: Vitals,
    pub fluids: Fluids,
    /// Block being mined and progress from 0 to 1.
    pub mining: Option<(IVec3, f32)>,
    /// Progress of the hand swing; 1 means the hand is at rest.
    pub swing: f32,
    /// Distance-driven angle of the walking motion, and its strength 0..1.
    pub bob_phase: f32,
    pub bob_amount: f32,
    /// Leg angle of the walk, for the third-person body.
    pub stride: f32,
    /// Blocks broken since last drained, for debris effects.
    pub broken: Vec<(IVec3, Block)>,
    pub mobs: Mobs,
    pub drops: Drops,
    /// Sounds to play, drained every frame.
    pub cues: Vec<Heard>,
    /// The weather outside, set by whoever runs the game.
    pub air: Air,
    /// What it is like where the player stands.
    pub around: Surroundings,
    /// Progress through a mouthful, 0 when not eating.
    pub eating: f32,
    /// How much the body is in swimming pose, 0..1, and the stroke angle.
    pub swim: f32,
    pub swim_phase: f32,
    prick_wait: f32,
    dig_wait: f32,
    stroke_wait: f32,
    /// 0 while the hand is lowered to change items, 1 when raised.
    pub equip: f32,
    /// Whether the current swing is putting a block down.
    pub placing: bool,
    held: Option<Block>,
    attack_wait: f32,
    place_wait: f32,
}

impl Session {
    pub fn new(mode: Mode, spawn: Vec3) -> Self {
        Self {
            id: PlayerId::default(),
            mode,
            progress: Progress::default(),
            heat: 0,
            stations: Stations::default(),
            open_station: false,
            sneaking: false,
            placing_held: false,
            night: false,
            player: Player::new(spawn),
            inventory: Inventory::new(mode),
            vitals: Vitals::default(),
            fluids: Fluids::default(),
            mining: None,
            swing: 1.0,
            bob_phase: 0.0,
            bob_amount: 0.0,
            stride: 0.0,
            broken: Vec::new(),
            mobs: Mobs::default(),
            drops: Drops::default(),
            cues: Vec::new(),
            air: Air::default(),
            around: Surroundings::default(),
            eating: 0.0,
            swim: 0.0,
            swim_phase: 0.0,
            prick_wait: 0.0,
            dig_wait: 0.0,
            stroke_wait: 0.0,
            equip: 1.0,
            placing: false,
            held: None,
            attack_wait: 0.0,
            place_wait: 0.0,
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.mining = None;
        if mode == Mode::Survival {
            self.player.flying = false;
        }
    }

    /// Looks for stations in reach, for the crafting screen.
    pub fn survey(&mut self, terrain: &impl Terrain) {
        self.stations = Stations::around(terrain, self.player.position.floor().as_ivec3());
    }

    /// Does what a player asked. Commands for someone else are ignored.
    pub fn apply(&mut self, command: Command) -> bool {
        if command.player != self.id {
            return false;
        }
        match command.action {
            Action::Craft(index) => return self.craft(index),
            Action::Pin(block) => self.progress.pinned = block,
            Action::MoveSlot(from, to) => self.inventory.move_slot(from, to),
            Action::FillSlot(slot, block) => {
                if self.mode != Mode::Creative {
                    return false;
                }
                self.inventory.slots[slot] = Some(Stack { block, count: 1 });
            }
            Action::ClearSlot(slot) => self.inventory.slots[slot] = None,
            Action::ThrowSlot(slot) => self.throw_slot(slot),
            Action::ThrowHeld => self.throw_held(),
            Action::ToggleFlight => self.toggle_flight(),
        }
        true
    }

    fn craft(&mut self, index: usize) -> bool {
        let Some(recipe) = RECIPES.get(index) else { return false };
        if !self.stations.has(recipe.station) || !recipe.make(&mut self.inventory, &mut self.heat) {
            return false;
        }
        self.notice(GameEvent::Crafted(recipe.out));
        true
    }

    /// Tells the tutorial and achievements, which do not count in creative.
    fn notice(&mut self, event: GameEvent) {
        if self.mode == Mode::Survival && self.progress.observe(event) {
            self.cues.push((Cue::Pickup, None));
        }
    }

    pub fn toggle_flight(&mut self) {
        if self.mode == Mode::Creative {
            self.player.flying = !self.player.flying;
            self.player.velocity = Vec3::ZERO;
        }
    }

    pub fn respawn(&mut self, spawn: Vec3) {
        self.player.teleport(spawn);
        self.vitals = Vitals::default();
        self.mining = None;
    }

    /// Camera offset from walking: (sideways, upward) in blocks.
    pub fn head_bob(&self) -> (f32, f32) {
        let side = self.bob_phase.cos() * 0.035;
        let up = self.bob_phase.sin().abs() * 0.07;
        (side * self.bob_amount, up * self.bob_amount)
    }

    /// How red the screen should be.
    pub fn hurt_level(&self) -> f32 {
        if self.mode != Mode::Survival {
            return 0.0;
        }
        // A faint pulse stays on while health is very low.
        let low = if self.vitals.health <= 4.0 { 0.35 } else { 0.0 };
        self.vitals.flash().max(low)
    }

    pub fn target(&self, terrain: &impl Terrain) -> Option<Hit> {
        raycast(self.player.eye(), self.player.look_direction(), REACH, terrain)
    }

    fn start_swing(&mut self) {
        if self.swing >= 1.0 {
            self.swing = 0.0;
        }
    }

    pub fn update(&mut self, input: Input, buttons: Buttons, dt: f32, terrain: &mut impl Terrain) {
        let (grounded, sinking) = (self.player.on_ground, self.player.velocity.y);
        let was_wet = terrain.block(self.player.position.floor().as_ivec3()).is_water();
        let health = self.vitals.health;
        let stride = self.stride;
        let mut input = input;
        let survival = self.mode == Mode::Survival;
        self.sneaking = input.descend;
        self.progress.tick(dt);
        if survival {
            self.watch_night(terrain);
        }
        // Too hungry to run, and the cold stiffens the legs.
        input.sprint &= !survival || self.vitals.food > HUNGRY;
        self.player.pace = if survival && self.vitals.warmth < -FELT { 0.78 } else { 1.0 };
        let fallen = self.player.update(input, dt, &|p| terrain.block(p));

        let speed = self.player.velocity.with_y(0.0).length();
        if self.player.on_ground && !self.player.flying && speed > 0.5 {
            self.bob_phase = (self.bob_phase + speed * dt * 1.7).rem_euclid(std::f32::consts::TAU);
            self.stride = (self.stride + speed * dt * 3.9).rem_euclid(std::f32::consts::TAU);
            self.bob_amount = (self.bob_amount + dt * 8.0).min(1.0);
        } else {
            self.bob_amount = (self.bob_amount - dt * 8.0).max(0.0);
        }
        self.swing = (self.swing + dt / SWING_SECONDS).min(1.0);
        let held = self.inventory.selected_block();
        if held != self.held {
            self.held = held;
            self.equip = 0.0;
        }
        self.equip = (self.equip + dt / EQUIP_SECONDS).min(1.0);

        if self.mode == Mode::Survival {
            let feet = terrain.block(self.player.position.floor().as_ivec3());
            let waist = terrain.block((self.player.position + Vec3::Y * 0.9).floor().as_ivec3());
            let head = terrain.block(self.player.eye().floor().as_ivec3());
            self.vitals.update(dt, fallen, feet.is_lava() || waist.is_lava(), head.is_water());
            let effort = if speed > 6.0 {
                3.0
            } else if speed > 0.5 {
                1.6
            } else {
                1.0
            };
            let heat = if self.vitals.warmth > FELT { 1.8 } else { 1.0 };
            self.vitals.digest(dt, effort * heat);
            let torch = self.inventory.selected_block() == Some(Block::Torch);
            self.around = climate::surroundings(terrain, self.player.position, self.air, torch);
            let swimming = feet.is_water() || waist.is_water();
            self.vitals.feel(dt, self.around.warmth, swimming, self.around.rained_on);
            self.prick_wait -= dt;
            if self.prick_wait <= 0.0 && climate::pricked(terrain, self.player.position, 0.3, 1.8) {
                self.prick_wait = 0.6;
                self.vitals.hurt(1.0);
            }
        }

        let damage = self.mobs.update(dt, terrain, self.player.position, survival);
        if damage > 0.0 {
            self.vitals.hurt(damage);
        }
        for (kind, at) in self.mobs.loot.drain(..) {
            let (meat, most) = kind.meat();
            let count = 1 + noise::hash(at.x.to_bits() as u64, at.z.to_bits() as i32, 5, 9) % u64::from(most);
            for _ in 0..count {
                self.drops.spawn((at + Vec3::Y * 0.2).floor().as_ivec3(), meat);
            }
        }
        self.attack(buttons.attack, dt, terrain);
        self.place(buttons.place, dt, terrain);
        self.fluids.tick(dt, terrain);
        let picked = self.drops.update(dt, terrain, self.player.position, &mut self.inventory);
        if picked > 0 {
            self.cues.push((Cue::Pickup, None));
        }
        for block in std::mem::take(&mut self.drops.taken) {
            self.notice(GameEvent::Gathered(block, self.inventory.count(block)));
        }

        let feet = self.player.position;
        for at in std::mem::take(&mut self.drops.burnt) {
            self.cues.push((Cue::Burn, Some(at)));
            self.notice(GameEvent::Burned);
        }
        let afloat = terrain.block((feet + Vec3::Y * 0.6).floor().as_ivec3()).is_water();
        let swimming = afloat && !self.player.on_ground && !self.player.flying;
        self.swim = (self.swim + if swimming { dt * 4.0 } else { -dt * 5.0 }).clamp(0.0, 1.0);
        if self.swim > 0.0 {
            // Treading water is slow; a swimmer under way strokes faster.
            let effort = 3.0 + self.player.velocity.length().min(5.0) * 0.8;
            self.swim_phase = (self.swim_phase + effort * dt).rem_euclid(std::f32::consts::TAU);
        }
        let under = terrain.block((feet - Vec3::Y * 0.1).floor().as_ivec3());
        let wet = terrain.block(feet.floor().as_ivec3()).is_water();
        // A foot lands every half turn of the legs.
        let half = std::f32::consts::PI;
        if self.player.on_ground && (stride / half).floor() != (self.stride / half).floor() && under.is_solid() {
            self.cues.push((Cue::Step(under), None));
        }
        if self.player.on_ground && !grounded && sinking < -7.0 && under.is_solid() {
            self.cues.push((Cue::Land(under), None));
        }
        if wet && !was_wet && sinking < -2.0 {
            self.cues.push((Cue::Splash, None));
        }
        self.stroke_wait -= dt;
        if wet && !self.player.on_ground && self.player.velocity.length() > 1.5 && self.stroke_wait <= 0.0 {
            self.stroke_wait = 0.75;
            self.cues.push((Cue::Stroke, None));
        }
        if self.vitals.health < health {
            self.cues.push((Cue::Hurt, None));
        }
        for (kind, at) in self.mobs.calls.drain(..) {
            self.cues.push((Cue::Call(kind), Some(at)));
        }
    }

    /// Notices a night spent under cover, and the morning after.
    fn watch_night(&mut self, terrain: &impl Terrain) {
        if self.air.daylight < 0.25 {
            let head = self.player.eye().floor().as_ivec3();
            let covered = (1..=6).any(|up| {
                let above = terrain.block(head + IVec3::Y * up);
                above.is_solid() && !above.is_leaves()
            });
            self.night = true;
            if covered {
                self.notice(GameEvent::Sheltered);
            }
        } else if self.night && self.air.daylight > 0.7 {
            self.night = false;
            self.notice(GameEvent::Survived);
        }
    }

    /// The pick needed to get the block being mined, if the held one will not do.
    pub fn missing_pick(&self, terrain: &impl Terrain) -> Option<u8> {
        let (target, _) = self.mining?;
        let need = terrain.block(target).required_pick();
        (self.pick_tier() < need).then_some(need)
    }

    fn pick_tier(&self) -> u8 {
        match self.inventory.selected_block().and_then(Block::tool) {
            Some((Tool::Pick, tier)) => tier,
            _ => 0,
        }
    }

    fn attack(&mut self, held: bool, dt: f32, terrain: &mut impl Terrain) {
        if !held {
            self.attack_wait = 0.0;
            self.mining = None;
            return;
        }
        self.attack_wait -= dt;
        self.placing = false;
        self.start_swing();
        // An animal in front of the block takes the blow instead.
        let (eye, look) = (self.player.eye(), self.player.look_direction());
        let wall = self
            .target(terrain)
            .and_then(|h| mobs::ray_box(eye, look, h.block.as_vec3(), h.block.as_vec3() + Vec3::ONE));
        if let Some((index, distance)) = self.mobs.raycast(eye, look, REACH)
            && wall.is_none_or(|w| distance < w)
        {
            self.mining = None;
            if self.attack_wait <= 0.0 {
                self.attack_wait = STRIKE;
                self.mobs.strike(index, self.player.position);
                self.cues.push((Cue::Hit, None));
            }
            return;
        }
        let Some(hit) = self.target(terrain) else {
            self.mining = None;
            return;
        };
        let block = terrain.block(hit.block);
        match self.mode {
            Mode::Creative => {
                if self.attack_wait <= 0.0 && self.remove(hit.block, terrain) {
                    self.attack_wait = REPEAT;
                }
            }
            Mode::Survival => {
                let Some(hardness) = block.hardness() else {
                    self.mining = None;
                    return;
                };
                let step = dt * block.speed_with(self.inventory.selected_block()) / hardness;
                let done = match self.mining {
                    Some((target, progress)) if target == hit.block => progress + step,
                    _ => step,
                };
                if done < 1.0 {
                    self.mining = Some((hit.block, done));
                    self.dig_wait -= dt;
                    if self.dig_wait <= 0.0 {
                        self.dig_wait = 0.24;
                        self.cues.push((Cue::Dig(block), Some(hit.block.as_vec3() + Vec3::splat(0.5))));
                    }
                } else {
                    self.mining = None;
                    self.remove(hit.block, terrain);
                }
            }
        }
    }

    fn remove(&mut self, p: IVec3, terrain: &mut impl Terrain) -> bool {
        let block = terrain.block(p);
        if !terrain.set_block(p, Block::Air) {
            return false;
        }
        self.broken.push((p, block));
        self.cues.push((Cue::Break(block), Some(p.as_vec3() + Vec3::splat(0.5))));
        // Without a good enough pick, rock just crumbles.
        if self.mode != Mode::Survival || self.pick_tier() >= block.required_pick() {
            self.drops.spawn(p, block);
        }
        // A plant or torch goes with the block it stood on.
        let above = terrain.block(p + IVec3::Y);
        if above.needs_support() && terrain.set_block(p + IVec3::Y, Block::Air) {
            self.broken.push((p + IVec3::Y, above));
            self.drops.spawn(p + IVec3::Y, above);
        }
        self.fluids.wake(p, terrain);
        true
    }

    fn launch(&mut self, block: Block) {
        let look = self.player.look_direction();
        let from = self.player.eye() + look * 0.4 - Vec3::Y * 0.25;
        self.drops.throw(from, look * 6.5 + Vec3::Y * 1.2, block);
    }

    /// Tosses one of the held item.
    pub fn throw_held(&mut self) {
        let Some(block) = self.inventory.selected_block() else { return };
        self.inventory.use_selected();
        self.launch(block);
        self.placing = true;
        self.swing = 0.0;
    }

    /// Tosses a whole stack, when it is dragged out of the inventory.
    pub fn throw_slot(&mut self, index: usize) {
        if let Some(Stack { block, count }) = self.inventory.slots[index].take() {
            // Each item is drawn on its own, so a big stack flies out in part.
            for _ in 0..count.min(64) {
                self.launch(block);
            }
        }
    }

    fn eat(&mut self, food: f32, dt: f32) {
        // A nearly full stomach wants no more.
        if self.mode != Mode::Survival || self.vitals.food > MAX_FOOD - 1.0 {
            self.eating = 0.0;
            return;
        }
        let bites = |t: f32| (t * 4.0 / EAT_SECONDS) as i32;
        let next = self.eating + dt;
        if bites(next) > bites(self.eating) {
            self.cues.push((Cue::Eat, None));
        }
        self.eating = next;
        if self.eating >= EAT_SECONDS {
            self.eating = 0.0;
            self.vitals.eat(food);
            self.inventory.use_selected();
            self.notice(GameEvent::Ate);
        }
    }

    /// Scoops up a source, or pours one out.
    fn use_bucket(&mut self, terrain: &mut impl Terrain) -> bool {
        let survival = self.mode == Mode::Survival;
        let pour = match self.inventory.selected_block() {
            Some(Block::WaterBucket) => Some(Block::Water),
            Some(Block::LavaBucket) => Some(Block::Lava),
            _ => None,
        };
        let Some(fluid) = pour else {
            // Only still sources can be collected, not the flow from them.
            let source = |b: Block| b.is_targetable() || matches!(b.fluid(), Some((_, 0)));
            let Some(hit) = raycast_until(self.player.eye(), self.player.look_direction(), REACH, terrain, source)
            else {
                return false;
            };
            let full = match terrain.block(hit.block).fluid() {
                Some((Fluid::Water, 0)) => Block::WaterBucket,
                Some((Fluid::Lava, 0)) => Block::LavaBucket,
                _ => return false,
            };
            if survival && !self.inventory.swap_selected(full) {
                return false;
            }
            if !survival {
                self.inventory.add(full);
            }
            self.cues.push((Cue::Fill, None));
            terrain.set_block(hit.block, Block::Air);
            self.fluids.wake(hit.block, terrain);
            return true;
        };
        let Some(hit) = self.target(terrain) else { return false };
        let spot = if terrain.block(hit.block).is_plant() { hit.block } else { hit.before };
        let existing = terrain.block(spot);
        let free = existing == Block::Air || existing.is_liquid() || existing.needs_support();
        if !free || spot.y >= HEIGHT || !terrain.set_block(spot, fluid) {
            return false;
        }
        self.cues.push((Cue::Pour, None));
        self.fluids.wake(spot, terrain);
        if survival {
            self.inventory.swap_selected(Block::Bucket);
        }
        true
    }

    fn place(&mut self, held: bool, dt: f32, terrain: &mut impl Terrain) {
        let fresh = held && !std::mem::replace(&mut self.placing_held, held);
        self.placing_held = held;
        // Right click on a station opens it, unless crouching to build on it.
        if fresh && !self.sneaking && self.target(terrain).is_some_and(|hit| terrain.block(hit.block).is_station()) {
            self.open_station = true;
            // Nothing more happens until the button is let go.
            self.place_wait = f32::INFINITY;
            return;
        }
        if held && let Some(food) = self.inventory.selected_block().and_then(Block::food) {
            self.eat(food, dt);
            return;
        }
        self.eating = 0.0;
        if held && self.place_wait.is_infinite() {
            return;
        }
        if !held {
            self.place_wait = 0.0;
            return;
        }
        self.place_wait -= dt;
        if self.place_wait > 0.0 {
            return;
        }
        if self.inventory.selected_block().is_some_and(Block::is_bucket) {
            if self.use_bucket(terrain) {
                self.place_wait = REPEAT;
                self.placing = true;
                self.start_swing();
            }
            return;
        }
        let (Some(block), Some(hit)) = (self.inventory.selected_block(), self.target(terrain)) else {
            return;
        };
        if block.is_item() {
            return;
        }
        // Building onto a plant replaces it.
        let spot = if terrain.block(hit.block).is_plant() { hit.block } else { hit.before };
        let existing = terrain.block(spot);
        let free = existing == Block::Air || existing.is_liquid() || existing.needs_support();
        if block.needs_support() && (existing.is_liquid() || !supported(block, terrain.block(spot - IVec3::Y))) {
            return;
        }
        if !free || spot.y >= HEIGHT || (block.is_solid() && self.player.overlaps(spot)) {
            return;
        }
        if terrain.set_block(spot, block) {
            self.cues.push((Cue::Place(block), Some(spot.as_vec3() + Vec3::splat(0.5))));
            self.place_wait = REPEAT;
            self.placing = true;
            self.start_swing();
            self.fluids.wake(spot, terrain);
            if self.mode == Mode::Survival {
                self.inventory.use_selected();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Cue, Stack, vitals::MAX_HEALTH};
    use std::collections::HashMap;

    /// Stone floor up to y = 79 plus whatever the test changes.
    #[derive(Default)]
    struct Flat(HashMap<IVec3, Block>);

    impl Terrain for Flat {
        fn block(&self, p: IVec3) -> Block {
            self.0.get(&p).copied().unwrap_or(if p.y < 80 { Block::Stone } else { Block::Air })
        }

        fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize {
            self.0.extend(changes.iter().copied());
            changes.len()
        }
    }

    const UNDER: IVec3 = IVec3::new(0, 79, 0);

    /// A player standing on the floor looking straight down.
    fn standing(mode: Mode) -> (Session, Flat) {
        let mut s = Session::new(mode, Vec3::new(0.5, 80.001, 0.5));
        s.player.pitch = -1.55;
        (s, Flat::default())
    }

    fn hold(s: &mut Session, world: &mut Flat, buttons: Buttons, seconds: f32) {
        for _ in 0..(seconds * 60.0).round() as u32 {
            s.update(Input::default(), buttons, 1.0 / 60.0, world);
        }
    }

    const ATTACK: Buttons = Buttons { attack: true, place: false };
    const PLACE: Buttons = Buttons { attack: false, place: true };

    #[test]
    fn mining_placing_buckets_and_pickups_are_heard() {
        let (mut s, mut world) = standing(Mode::Survival);
        world.set_block(UNDER, Block::Dirt);
        let mut heard = Vec::new();
        for (buttons, seconds) in [(Buttons { attack: true, place: false }, 1.0), (Buttons::default(), 1.5)] {
            hold(&mut s, &mut world, buttons, seconds);
        }
        heard.extend(s.cues.drain(..).map(|c| c.0));
        for expected in [Cue::Dig(Block::Dirt), Cue::Break(Block::Dirt), Cue::Pickup] {
            assert!(heard.contains(&expected), "{expected:?} missing from {heard:?}");
        }
        s.player.pitch = -0.6;
        hold(&mut s, &mut world, PLACE, 0.1);
        assert!(s.cues.iter().any(|c| matches!(c.0, Cue::Place(_))), "{:?}", s.cues);
    }

    #[test]
    fn a_bucket_moves_water_from_place_to_place() {
        let (mut s, mut world) = standing(Mode::Survival);
        s.player.pitch = -0.6;
        let bucket = s.inventory.slots.iter().position(|x| x.is_some_and(|x| x.block == Block::Bucket));
        s.inventory.selected = bucket.expect("survival starts with a bucket");
        let pond = s.target(&world).expect("ground ahead").before;
        world.set_block(pond, Block::Water);
        hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
        assert_eq!(s.inventory.selected_block(), Some(Block::WaterBucket));
        assert!(!world.block(pond).is_water());
        hold(&mut s, &mut world, Buttons::default(), 0.1);
        hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
        assert_eq!(s.inventory.selected_block(), Some(Block::Bucket));
        assert_eq!(world.block(pond), Block::Water);
    }

    #[test]
    fn raycast_reports_the_face_that_was_hit() {
        let world = Flat::default();
        let hit = raycast(Vec3::new(0.5, 82.5, 0.5), Vec3::new(0.3, -1.0, 0.0), 6.0, &world).unwrap();
        assert_eq!(hit.before, hit.block + IVec3::Y);
        assert_eq!(hit.block.y, 79);
        assert!(raycast(Vec3::new(0.5, 82.5, 0.5), Vec3::Y, 6.0, &world).is_none());
    }

    #[test]
    fn creative_breaks_instantly_and_drops_the_block() {
        let (mut s, mut world) = standing(Mode::Creative);
        hold(&mut s, &mut world, ATTACK, 1.0 / 60.0);
        assert_eq!(world.block(UNDER), Block::Air);
        assert_eq!(s.broken, vec![(UNDER, Block::Stone)]);
        assert!(s.swing < 1.0, "the hand swings");
        assert_eq!(s.drops.list.len(), 1);
    }

    #[test]
    fn survival_takes_time_and_the_drop_is_picked_up() {
        let (mut s, mut world) = standing(Mode::Survival);
        s.inventory.slots[0] = Some(Stack { block: Block::WoodPick, count: 1 });
        hold(&mut s, &mut world, ATTACK, 0.5);
        assert_eq!(world.block(UNDER), Block::Stone);
        assert!(s.mining.is_some_and(|(p, done)| p == UNDER && done > 0.4));
        hold(&mut s, &mut world, ATTACK, 0.5);
        assert_eq!(world.block(UNDER), Block::Air);
        hold(&mut s, &mut world, Buttons::default(), 1.5);
        assert!(s.drops.list.is_empty());
        assert_eq!(s.inventory.count(Block::Stone), 1);
    }

    #[test]
    fn rock_crumbles_to_nothing_without_the_right_pick() {
        let (mut s, mut world) = standing(Mode::Survival);
        hold(&mut s, &mut world, ATTACK, 1.0);
        assert_eq!(s.missing_pick(&world), Some(1));
        hold(&mut s, &mut world, ATTACK, 1.0);
        assert_eq!(world.block(UNDER), Block::Air);
        assert!(s.drops.list.is_empty());
    }

    #[test]
    fn a_workbench_opens_and_lets_tools_be_made() {
        use crate::game::command::{Action, Command};
        use crate::game::craft::recipe_for;
        let (mut s, mut world) = standing(Mode::Survival);
        s.player.pitch = -0.6;
        for block in [Block::Planks, Block::Planks, Block::Planks, Block::Stick, Block::Stick] {
            s.inventory.add(block);
        }
        let pick = Command { player: s.id, action: Action::Craft(recipe_for(Block::WoodPick).unwrap()) };
        s.survey(&world);
        assert!(!s.apply(pick), "no bench yet");

        let spot = s.target(&world).expect("ground ahead").before;
        world.set_block(spot, Block::Workbench);
        hold(&mut s, &mut world, PLACE, 0.5);
        assert!(std::mem::take(&mut s.open_station));
        s.survey(&world);
        assert!(s.apply(pick));
        assert_eq!(s.inventory.count(Block::WoodPick), 1);
        assert!(s.progress.has(2), "made the first tool");
        assert!(!s.apply(Command { player: crate::game::command::PlayerId(1), ..pick }));

        // A tool is not something to build with.
        s.inventory.selected =
            s.inventory.slots.iter().position(|x| x.is_some_and(|x| x.block == Block::WoodPick)).unwrap();
        hold(&mut s, &mut world, Buttons::default(), 0.1);
        world.set_block(spot, Block::Air);
        hold(&mut s, &mut world, PLACE, 0.5);
        assert_eq!(world.block(spot), Block::Air);
    }

    #[test]
    fn a_night_under_a_roof_is_noticed_and_so_is_the_morning() {
        let (mut s, mut world) = standing(Mode::Survival);
        world.set_block(IVec3::new(0, 83, 0), Block::Planks);
        s.air.daylight = 0.0;
        hold(&mut s, &mut world, Buttons::default(), 0.1);
        assert!(s.progress.has(1) && !s.progress.has(0));
        s.air.daylight = 1.0;
        hold(&mut s, &mut world, Buttons::default(), 0.1);
        assert!(s.progress.has(0));
    }

    #[test]
    fn placing_uses_up_survival_items_but_not_creative_ones() {
        for (mode, left) in [(Mode::Survival, 1), (Mode::Creative, 1)] {
            let (mut s, mut world) = standing(mode);
            s.player.pitch = -0.6;
            if mode == Mode::Survival {
                s.inventory.add(Block::Dirt);
                s.inventory.add(Block::Dirt);
            }
            hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
            assert_eq!(world.0.len(), 1, "{mode:?}");
            assert_eq!(s.inventory.slots[0].unwrap().count, left);
        }
    }

    #[test]
    fn water_flows_into_a_dug_hole() {
        let (mut s, mut world) = standing(Mode::Creative);
        world.set_block(UNDER + IVec3::X, Block::Water);
        hold(&mut s, &mut world, ATTACK, 1.0 / 60.0);
        hold(&mut s, &mut world, Buttons::default(), 1.0);
        assert!(world.block(UNDER).is_water());
    }

    #[test]
    fn a_block_cannot_be_placed_inside_the_player() {
        let (mut s, mut world) = standing(Mode::Creative);
        hold(&mut s, &mut world, PLACE, 0.5);
        assert!(world.0.is_empty());
    }

    #[test]
    fn falling_hurts_survival_players_only() {
        for (mode, hurt) in [(Mode::Survival, true), (Mode::Creative, false)] {
            let mut s = Session::new(mode, Vec3::new(0.5, 92.0, 0.5));
            hold(&mut s, &mut Flat::default(), Buttons::default(), 2.0);
            assert_eq!(s.vitals.health < MAX_HEALTH, hurt, "{mode:?} {}", s.vitals.health);
        }
    }

    #[test]
    fn drowning_and_lava_can_kill() {
        let mut v = Vitals::default();
        for _ in 0..600 {
            v.update(0.1, 0.0, false, true);
        }
        assert!(v.dead());
        let mut v = Vitals::default();
        for _ in 0..50 {
            v.update(0.1, 0.0, true, false);
        }
        assert!(v.dead());
    }

    #[test]
    fn walking_bobs_the_head_and_standing_does_not() {
        let (mut s, mut world) = standing(Mode::Survival);
        hold(&mut s, &mut world, Buttons::default(), 0.5);
        assert_eq!(s.head_bob(), (0.0, 0.0));
        let walk = Input { forward: true, ..Default::default() };
        for _ in 0..30 {
            s.update(walk, Buttons::default(), 1.0 / 60.0, &mut world);
        }
        assert!(s.bob_amount > 0.9);
    }

    #[test]
    fn only_creative_can_fly() {
        let (mut s, _) = standing(Mode::Survival);
        s.toggle_flight();
        assert!(!s.player.flying);
        s.set_mode(Mode::Creative);
        s.toggle_flight();
        assert!(s.player.flying);
        s.set_mode(Mode::Survival);
        assert!(!s.player.flying);
    }

    #[test]
    fn a_killed_pig_leaves_pork_that_can_be_eaten() {
        let (mut s, mut world) = standing(Mode::Survival);
        s.mobs.loot.push((mobs::Kind::Pig, Vec3::new(4.5, 80.0, 0.5)));
        hold(&mut s, &mut world, Buttons::default(), 0.1);
        assert!((1..=3).contains(&s.drops.list.len()));
        assert!(s.drops.list.iter().all(|d| d.block == Block::Porkchop));

        s.inventory.slots[0] = Some(Stack { block: Block::Porkchop, count: 2 });
        hold(&mut s, &mut world, PLACE, 2.0);
        assert_eq!(s.inventory.slots[0].unwrap().count, 2, "nothing to gain on a full stomach");
        s.vitals.food = 5.0;
        hold(&mut s, &mut world, PLACE, 1.5);
        assert_eq!(s.inventory.slots[0].unwrap().count, 1);
        assert!(s.vitals.food > 10.0 && world.0.is_empty(), "{}", s.vitals.food);
        assert!(s.cues.iter().any(|c| c.0 == Cue::Eat));
    }

    #[test]
    fn thrown_items_burn_in_lava() {
        let (mut s, mut world) = standing(Mode::Survival);
        for dx in 1..8 {
            world.set_block(UNDER + IVec3::X * dx, Block::Lava);
        }
        s.player.pitch = -0.3;
        s.inventory.slots[0] = Some(Stack { block: Block::Dirt, count: 3 });
        s.throw_held();
        assert_eq!(s.inventory.slots[0].unwrap().count, 2);
        hold(&mut s, &mut world, Buttons::default(), 2.0);
        assert!(s.drops.list.is_empty() && s.cues.iter().any(|c| c.0 == Cue::Burn));
    }

    #[test]
    fn a_torch_needs_something_under_it() {
        let (mut s, mut world) = standing(Mode::Creative);
        s.player.pitch = -0.6;
        s.inventory.slots[0] = Some(Stack { block: Block::Torch, count: 1 });
        let spot = s.target(&world).expect("ground ahead").before;
        hold(&mut s, &mut world, PLACE, 1.0 / 60.0);
        assert_eq!(world.block(spot), Block::Torch);
        s.remove(spot - IVec3::Y, &mut world);
        assert_eq!(world.block(spot), Block::Air);
        assert!(s.drops.list.iter().any(|d| d.block == Block::Torch));
    }

    #[test]
    fn coal_comes_out_only_with_a_pick() {
        let (mut s, mut world) = standing(Mode::Survival);
        world.set_block(UNDER, Block::CoalOre);
        s.remove(UNDER, &mut world);
        assert!(s.drops.list.is_empty());
        s.inventory.slots[0] = Some(Stack { block: Block::WoodPick, count: 1 });
        world.set_block(UNDER, Block::CoalOre);
        s.remove(UNDER, &mut world);
        assert_eq!(s.drops.list.len(), 1);
    }

    /// The flat floor, in a chosen biome.
    struct Land(Flat, crate::world::worldgen::Biome);

    impl Terrain for Land {
        fn block(&self, p: IVec3) -> Block {
            self.0.block(p)
        }

        fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize {
            self.0.set_blocks(changes)
        }

        fn biome(&self, _: i32, _: i32) -> Option<crate::world::worldgen::Biome> {
            Some(self.1)
        }
    }

    #[test]
    fn snow_chills_and_desert_noon_bakes() {
        use crate::world::worldgen::Biome;
        for (biome, sign) in [(Biome::Snowfield, -1.0), (Biome::Desert, 1.0), (Biome::Plains, 0.0)] {
            let (mut s, _) = standing(Mode::Survival);
            let mut land = Land(Flat::default(), biome);
            for _ in 0..60 * 60 {
                s.update(Input::default(), Buttons::default(), 1.0 / 60.0, &mut land);
            }
            let warmth = s.vitals.warmth;
            if sign == 0.0 {
                assert!(warmth.abs() < 0.1 && s.vitals.health == MAX_HEALTH, "{warmth}");
            } else {
                assert!(warmth * sign > 0.72 && s.vitals.health < MAX_HEALTH, "{biome:?} {warmth}");
            }
        }
    }
}
