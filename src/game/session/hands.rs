//! What the player does with the two mouse buttons.

use super::*;

impl Session {
    /// The pick needed to get the block being mined, if the held one will not do.
    pub fn missing_pick(&self, terrain: &impl Terrain) -> Option<u8> {
        let (target, _) = self.mining?;
        let need = terrain.block(target).required_pick();
        (self.pick_tier() < need).then_some(need)
    }

    pub(super) fn pick_tier(&self) -> u8 {
        match self.inventory.selected_block().and_then(Block::tool) {
            Some((Tool::Pick, tier)) => tier,
            _ => 0,
        }
    }

    pub(super) fn attack(&mut self, held: bool, dt: f32, terrain: &mut impl Terrain) {
        if !held {
            self.attack_wait = 0.0;
            self.mining = None;
            return;
        }
        self.attack_wait -= dt;
        self.placing = false;
        self.start_swing();
        if self.knock(terrain) {
            self.mining = None;
            return;
        }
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

    pub(super) fn remove(&mut self, p: IVec3, terrain: &mut impl Terrain) -> bool {
        let block = terrain.block(p);
        // What is inside would be lost with it.
        if block == Block::Chest && !self.clear_chest(p) {
            self.say("Empty the chest first".into());
            return false;
        }
        // Picking a ripe plant that fruits again leaves it standing.
        let again =
            block.crop().filter(|&(crop, stage)| self.mode == Mode::Survival && stage + 1 == STAGES && crop.regrows());
        let left = again.map_or(Block::Air, |(crop, _)| crop.block(1));
        // Fish meal in the bed gives one more.
        let rich = matches!(terrain.block(p - IVec3::Y).soil(), Some((Feed::Rich, _)));
        if !terrain.set_block(p, left) {
            return false;
        }
        if rich && let Some((crop, _)) = block.crop().filter(|&(_, stage)| stage + 1 == STAGES) {
            self.drops.spawn(p, crop.produce());
        }
        self.broken.push((p, block));
        self.cues.push((Cue::Break(block), Some(p.as_vec3() + Vec3::splat(0.5))));
        // Without a good enough pick, rock just crumbles.
        if self.mode != Mode::Survival || self.pick_tier() >= block.required_pick() {
            self.leave(p, block);
        }
        // A plant or torch goes with the block it stood on.
        let above = terrain.block(p + IVec3::Y);
        if above.needs_support() && terrain.set_block(p + IVec3::Y, Block::Air) {
            self.broken.push((p + IVec3::Y, above));
            self.leave(p + IVec3::Y, above);
        }
        self.fluids.wake(p, terrain);
        true
    }

    /// Drops what comes out of a broken block.
    pub(super) fn leave(&mut self, p: IVec3, block: Block) {
        let roll = noise::hash(p.x as u64, p.z, p.y, 23);
        if let Some((crop, stage)) = block.crop() {
            let ripe = stage + 1 == STAGES;
            // An unripe plant gives back only what was planted.
            let count = if ripe { 2 + roll % 2 } else { 1 };
            for _ in 0..count {
                self.drops.spawn(p, crop.produce());
            }
            if ripe {
                self.notice(GameEvent::Harvested { winter: self.air.season() == Season::Snow });
            }
            return;
        }
        // Wild seed hides in the grass.
        if block == Block::TallGrass && self.mode == Mode::Survival && roll.is_multiple_of(5) {
            // Mostly of the season, now and then a keepsake for another.
            let season = self.air.season();
            let now: Vec<Crop> = Crop::ALL.iter().copied().filter(|c| c.grows_in(season)).collect();
            let from: &[Crop] = if (roll / 5).is_multiple_of(5) { Crop::ALL } else { &now };
            self.drops.spawn(p, from[(roll / 25) as usize % from.len()].produce());
        }
        self.drops.spawn(p, if block.soil().is_some() { Block::Dirt } else { block });
    }

    pub(super) fn launch(&mut self, block: Block) {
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
        if let Some(Stack { block, count }) = self.stack_mut(index).and_then(Option::take) {
            // Each item is drawn on its own, so a big stack flies out in part.
            for _ in 0..count.min(64) {
                self.launch(block);
            }
        }
    }

    pub(super) fn eat(&mut self, food: f32, dt: f32) {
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
    pub(super) fn use_bucket(&mut self, terrain: &mut impl Terrain) -> bool {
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

    pub(super) fn place(&mut self, held: bool, dt: f32, terrain: &mut impl Terrain) {
        let fresh = held && !std::mem::replace(&mut self.placing_held, held);
        self.placing_held = held;
        // Right click on a station opens it, unless crouching to build on it.
        // A chest opens the same way.
        if fresh
            && !self.sneaking
            && let Some(hit) = self.target(terrain)
        {
            let block = terrain.block(hit.block);
            if block == Block::Chest {
                self.open_chest(hit.block);
            } else if block.is_station() {
                self.open_station = true;
            }
            if block == Block::Chest || block.is_station() {
                // Nothing more happens until the button is let go.
                self.place_wait = f32::INFINITY;
                return;
            }
        }
        // Letting go lifts any wait left from a station or a bad season.
        if !held {
            self.place_wait = 0.0;
        }
        // A lift with something to do; otherwise it is only a block.
        if fresh
            && !self.sneaking
            && let Some(hit) = self.target(terrain)
            && terrain.block(hit.block) == Block::BuildLift
            && self.use_lift(hit.block, terrain)
        {
            self.place_wait = f32::INFINITY;
            return;
        }
        if fresh && (self.hatch(terrain) || self.use_vehicle(terrain)) {
            // Nothing more happens until the button is let go.
            self.place_wait = f32::INFINITY;
            return;
        }
        if self.wield(held, fresh, dt, terrain) {
            return;
        }
        if self.tend(held, dt, terrain) {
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
