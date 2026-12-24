//! Hoeing, planting and the passing of days.

use super::*;

impl Session {
    pub(super) fn say(&mut self, text: String) {
        self.note = Some((text, NOTE_SHOWN));
    }

    /// Fields grow, days turn and food ages.
    pub(super) fn pass_time(&mut self, dt: f32, terrain: &mut impl Terrain) {
        if let Some((_, left)) = &mut self.note {
            *left -= dt;
            if *left <= 0.0 {
                self.note = None;
            }
        }
        let (day, season) = (self.air.day, self.air.season());
        if let Some(before) = self.day.replace(day)
            && before != day
        {
            if self.mode == Mode::Survival {
                let lost = farm::spoil(&mut self.inventory, season);
                if lost > 0 {
                    self.say(format!("{lost} fresh food went bad overnight"));
                }
            }
            if Season::of(before) != season {
                self.say(format!("The {} has come", season.name().to_lowercase()));
                if Season::of(before) == Season::Snow {
                    self.notice(GameEvent::WinterOver);
                }
            }
        }
        let raining = self.air.rain > 0.5 && matches!(self.air.weather, Weather::Rain | Weather::Storm);
        let withered = self.farm.tick(dt, terrain, season, raining);
        if withered > 0 {
            self.say(format!("{withered} crops withered in the {}", season.name().to_lowercase()));
        }
    }

    /// Hoeing and planting with the right button. True if the button was
    /// meant for the field, so nothing is eaten or built.
    pub(super) fn tend(&mut self, held: bool, dt: f32, terrain: &mut impl Terrain) -> bool {
        let (Some(block), Some(hit)) = (self.inventory.selected_block(), self.target(terrain)) else {
            return false;
        };
        let ground = terrain.block(hit.block);
        let above = hit.block + IVec3::Y;
        let hoeing = block == Block::Hoe && matches!(ground, Block::Grass | Block::Dirt);
        let crop =
            block.planting().filter(|_| ground.crop().is_some() || matches!(ground, Block::Farmland | Block::Dirt));
        if !hoeing && crop.is_none() {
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
        if hoeing {
            if (over == Block::Air || over.is_plant()) && over.crop().is_none() {
                // Weeds go under the blade.
                if over.is_plant() {
                    self.remove(above, terrain);
                }
                terrain.set_block(hit.block, Block::Farmland);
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
            self.cues.push((Cue::Place(Block::Dirt), None));
            if self.mode == Mode::Survival {
                self.inventory.use_selected();
            }
            self.notice(GameEvent::Planted);
            self.worked();
        }
        true
    }

    pub(super) fn worked(&mut self) {
        self.place_wait = REPEAT;
        self.placing = true;
        self.start_swing();
    }
}
