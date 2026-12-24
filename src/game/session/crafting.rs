//! Working at a recipe.

use super::*;

/// A craft under way.
#[derive(Clone, Copy)]
pub struct Making {
    pub recipe: usize,
    /// Seconds worked so far.
    pub done: f32,
}

/// How the last craft ended.
#[derive(Clone, Copy)]
pub struct Made {
    pub recipe: usize,
    /// Where the result went, or None if it could not be made after all.
    pub slot: Option<usize>,
    pub age: f32,
}

impl Session {
    /// Starts on a recipe, or gives up on the one under way. Nothing is used
    /// up until the work is finished.
    pub(super) fn craft(&mut self, index: usize) -> bool {
        if self.making.take().is_some() {
            return true;
        }
        let Some(recipe) = RECIPES.get(index) else { return false };
        if !self.stations.has(recipe.station) || !recipe.affordable(&self.inventory, self.heat) {
            return false;
        }
        self.making = Some(Making { recipe: index, done: 0.0 });
        self.made = None;
        true
    }

    /// Carries the craft under way forward. It goes on with the recipe book
    /// closed, as long as the station is still in reach at the end.
    pub fn work(&mut self, dt: f32, terrain: &impl Terrain) {
        if let Some(made) = &mut self.made {
            made.age += dt;
            if made.age > MADE_SHOWN {
                self.made = None;
            }
        }
        let Some(mut making) = self.making else { return };
        let recipe = &RECIPES[making.recipe];
        let taps = |done: f32| (done / 0.5) as u32;
        if taps(making.done + dt) > taps(making.done) {
            self.cues.push((Cue::Dig(Block::Planks), None));
        }
        making.done += dt;
        if making.done < recipe.seconds() {
            self.making = Some(making);
            return;
        }
        self.making = None;
        self.survey(terrain);
        let before = self.inventory.slots;
        let done = self.stations.has(recipe.station) && recipe.make(&mut self.inventory, &mut self.heat);
        let count = |slot: Option<Stack>| slot.filter(|s| s.block == recipe.out).map_or(0, |s| s.count);
        let slot = self.inventory.slots.iter().zip(before).position(|(&now, was)| count(now) > count(was));
        self.made = Some(Made { recipe: making.recipe, slot: slot.filter(|_| done), age: 0.0 });
        if done {
            self.cues.push((Cue::Pickup, None));
            self.notice(GameEvent::Crafted(recipe.out));
            let lesson = match recipe.out {
                Block::Bow => Some("Hold right mouse to draw, let go to shoot"),
                Block::Musket => Some("Right click fires, then it reloads. The bang scatters game"),
                Block::AssemblyBench => Some("Set it down to build carts and boats"),
                Block::Cart => Some("Right click ground to set it down, then a cow close by"),
                Block::Boat => Some("Right click water to launch it, again to get in"),
                _ => None,
            };
            if let Some(lesson) = lesson {
                self.note = Some((lesson.to_string(), NOTE_SHOWN * 2.0));
            }
        }
    }
}
