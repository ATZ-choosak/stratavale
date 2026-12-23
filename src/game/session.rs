//! One player in one world: moving, breaking, placing and fighting.

use glam::{IVec3, Vec3};

use super::cue::{Cue, Heard};
use super::drops::Drops;
use super::mobs::{self, Mobs};
use super::player::{Input, Player};
use super::terrain::raycast_until;
use super::{Hit, Inventory, Mode, Terrain, Vitals, raycast};
use crate::world::block::{Block, Fluid};
use crate::world::chunk::HEIGHT;
use crate::world::fluid::Fluids;

const REACH: f32 = 5.5;
/// Delay between repeated actions while a mouse button is held.
const REPEAT: f32 = 0.22;
/// Seconds one swing of the hand takes.
const SWING_SECONDS: f32 = 0.34;
/// Seconds to raise the hand with a newly chosen item.
const EQUIP_SECONDS: f32 = 0.22;
/// Delay between blows on an animal.
const STRIKE: f32 = 0.45;

/// Mouse buttons held this frame.
#[derive(Default, Clone, Copy)]
pub struct Buttons {
    pub attack: bool,
    pub place: bool,
}

/// One game in progress.
pub struct Session {
    pub mode: Mode,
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
            mode,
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
        }

        let survival = self.mode == Mode::Survival;
        let damage = self.mobs.update(dt, terrain, self.player.position, survival);
        if damage > 0.0 {
            self.vitals.hurt(damage);
        }
        self.attack(buttons.attack, dt, terrain);
        self.place(buttons.place, dt, terrain);
        self.fluids.tick(dt, terrain);
        let picked = self.drops.update(dt, terrain, self.player.position, &mut self.inventory);
        if picked > 0 {
            self.cues.push((Cue::Pickup, None));
        }

        let feet = self.player.position;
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
                let done = match self.mining {
                    Some((target, progress)) if target == hit.block => progress + dt / hardness,
                    _ => dt / hardness,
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
        self.drops.spawn(p, block);
        // A plant goes with the block it grew on.
        let above = terrain.block(p + IVec3::Y);
        if above.is_plant() && terrain.set_block(p + IVec3::Y, Block::Air) {
            self.broken.push((p + IVec3::Y, above));
            self.drops.spawn(p + IVec3::Y, above);
        }
        self.fluids.wake(p, terrain);
        true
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
        let free = existing == Block::Air || existing.is_liquid() || existing.is_plant();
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
        // Building onto a plant replaces it.
        let spot = if terrain.block(hit.block).is_plant() { hit.block } else { hit.before };
        let existing = terrain.block(spot);
        let free = existing == Block::Air || existing.is_liquid() || existing.is_plant();
        if block.is_plant() && (existing.is_liquid() || !terrain.block(spot - IVec3::Y).supports_plants()) {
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
        let mut heard = Vec::new();
        for (buttons, seconds) in [(Buttons { attack: true, place: false }, 3.0), (Buttons::default(), 1.5)] {
            hold(&mut s, &mut world, buttons, seconds);
        }
        heard.extend(s.cues.drain(..).map(|c| c.0));
        for expected in [Cue::Dig(Block::Stone), Cue::Break(Block::Stone), Cue::Pickup] {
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
        hold(&mut s, &mut world, ATTACK, 1.0);
        assert_eq!(world.block(UNDER), Block::Stone);
        assert!(s.mining.is_some_and(|(p, done)| p == UNDER && done > 0.4));
        hold(&mut s, &mut world, ATTACK, 1.0);
        assert_eq!(world.block(UNDER), Block::Air);
        hold(&mut s, &mut world, Buttons::default(), 1.5);
        assert!(s.drops.list.is_empty());
        assert_eq!(s.inventory.slots[0], Some(Stack { block: Block::Stone, count: 1 }));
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
}
