//! Hoeing, planting and the passing of days.

use super::*;

impl Session {
    pub(super) fn say(&mut self, text: String) {
        self.note = Some((text, NOTE_SHOWN));
    }

    /// Fields grow, days turn and food ages.
    pub(super) fn pass_time(&mut self, dt: f32, terrain: &mut impl Terrain) {
        self.everyone(|s| {
            if let Some((_, left)) = &mut s.note {
                *left -= dt;
                if *left <= 0.0 {
                    s.note = None;
                }
            }
        });
        let (day, season) = (self.air.day, self.air.season());
        if let Some(before) = self.day.replace(day)
            && before != day
        {
            self.day_turned = true;
            if self.mode == Mode::Survival {
                self.everyone(|s| {
                    let lost = farm::spoil(&mut s.inventory, season);
                    // What rots is worth digging in.
                    for _ in 0..lost / 2 {
                        s.inventory.add(Block::Compost);
                    }
                    if lost > 0 {
                        s.say(format!("{lost} fresh food went bad overnight"));
                    }
                });
            }
            if Season::of(before) != season {
                self.announce(format!("The {} has come", season.name().to_lowercase()));
                if Season::of(before) == Season::Snow {
                    self.everyone(|s| s.notice(GameEvent::WinterOver));
                }
            }
        }
        let raining = self.air.rain > 0.5 && matches!(self.air.weather, Weather::Rain | Weather::Storm);
        if self.day_turned {
            self.day_turned = false;
            self.farm.dry_out(terrain, raining);
        }
        let (withered, parched) = self.farm.tick(dt, terrain, season, raining);
        if withered > 0 {
            self.announce(format!("{withered} crops withered in the {}", season.name().to_lowercase()));
        } else if parched > 0 {
            self.announce(format!("{parched} crops died of thirst"));
        }
    }
    /// Hoeing, watering, feeding and planting with the right button. True if
    /// the button was meant for the field, so nothing is eaten or built.
    pub(super) fn tend(&mut self, held: bool, dt: f32, terrain: &mut impl Terrain) -> bool {
        let Some(block) = self.inventory.selected_block() else { return false };
        if block == Block::WateringCan {
            self.water_bed(held, dt, terrain);
            return true;
        }
        let Some(hit) = self.target(terrain) else { return false };
        let ground = terrain.block(hit.block);
        let above = hit.block + IVec3::Y;
        let feed = match block {
            Block::Compost => Some(Feed::Compost),
            Block::FishMeal => Some(Feed::Rich),
            _ => None,
        };
        // Feeding aims at the bed or at what grows on it.
        let bed = if ground.crop().is_some() { hit.block - IVec3::Y } else { hit.block };
        let hungry = feed.is_some() && matches!(terrain.block(bed).soil(), Some((Feed::Nothing, _)));
        let hoeing = block == Block::Hoe && matches!(ground, Block::Grass | Block::DryGrass | Block::Dirt);
        let crop =
            block.planting().filter(|_| ground.crop().is_some() || ground.soil().is_some() || ground == Block::Dirt);
        if !hoeing && crop.is_none() && !hungry {
            return false;
        }
        self.eating = 0.0;
        if !held {
            return true;
        }
        self.place_wait -= dt;
        if self.place_wait > 0.0 {
            return true;
        }
        let over = terrain.block(above);
        if let (true, Some(feed), Some((_, wet))) = (hungry, feed, terrain.block(bed).soil()) {
            terrain.set_block(bed, Block::bed(feed, wet));
            self.farm.add_bed(bed);
            self.cues.push((Cue::Place(Block::Dirt), None));
            if self.mode == Mode::Survival {
                self.inventory.use_selected();
            }
            self.worked();
            return true;
        }
        if hoeing {
            if (over == Block::Air || over.is_plant()) && over.crop().is_none() {
                // Weeds go under the blade.
                if over.is_plant() {
                    self.remove(above, terrain);
                }
                terrain.set_block(hit.block, Block::Farmland);
                self.farm.add_bed(hit.block);
                self.cues.push((Cue::Dig(Block::Dirt), None));
                self.notice(GameEvent::Tilled);
                self.worked();
            }
            return true;
        }
        let Some(crop) = crop else { return true };
        // Only onto the top of the bed, and only into open air.
        if hit.before != above || over != Block::Air || !supported(crop.block(0), ground) {
            return true;
        }
        if !crop.grows_in(self.air.season()) && !farm::greenhouse(terrain, above) {
            self.say(format!("{} will not sprout in the {}", block.name(), self.air.season().name().to_lowercase()));
            self.place_wait = f32::INFINITY;
            return true;
        }
        if terrain.set_block(above, crop.block(0)) {
            self.farm.add(above);
            self.farm.add_bed(hit.block);
            self.cues.push((Cue::Place(Block::Dirt), None));
            if self.mode == Mode::Survival {
                self.inventory.use_selected();
            }
            self.notice(GameEvent::Planted);
            self.worked();
        }
        true
    }

    /// Fills the can at open water, or empties a splash of it onto a bed.
    fn water_bed(&mut self, held: bool, dt: f32, terrain: &mut impl Terrain) {
        self.eating = 0.0;
        if !held {
            return;
        }
        self.place_wait -= dt;
        if self.place_wait > 0.0 {
            return;
        }
        let wanted = |b: Block| b.is_targetable() || b.is_water();
        let Some(hit) = raycast_until(self.player.eye(), self.player.look_direction(), REACH, terrain, wanted) else {
            return;
        };
        let aimed = terrain.block(hit.block);
        if aimed.is_water() {
            self.can_water = CAN_HOLDS;
            self.cues.push((Cue::Fill, None));
            self.say("Watering can filled".to_string());
            self.worked();
            return;
        }
        let bed = if aimed.crop().is_some() { hit.block - IVec3::Y } else { hit.block };
        let Some((feed, false)) = terrain.block(bed).soil() else { return };
        if self.can_water == 0 && self.mode == Mode::Survival {
            self.say("The can is empty. Fill it at water".to_string());
            self.place_wait = f32::INFINITY;
            return;
        }
        terrain.set_block(bed, Block::bed(feed, true));
        self.farm.add_bed(bed);
        self.can_water = self.can_water.saturating_sub(1);
        self.cues.push((Cue::Pour, None));
        self.worked();
    }

    pub(super) fn worked(&mut self) {
        self.place_wait = REPEAT;
        self.placing = true;
        self.start_swing();
    }
}
