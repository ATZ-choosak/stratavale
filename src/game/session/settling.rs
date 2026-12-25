//! Running a colony of one's own: looking over the ground round the job board,
//! taking people in and letting the days go by.

use super::*;
use crate::game::colony::{self, Colony, Job, PEOPLE, Settler};

/// How far from the board a bed still belongs to the colony.
const BEDS_WITHIN: i32 = 20;
/// And a chest.
const CHESTS_WITHIN: i32 = 16;
/// Seconds between looks over the ground.
const LOOK: f32 = 5.0;
/// Food that must be laid by for every mouth, the newcomer's included.
const LARDER: u32 = 3;

impl Session {
    /// Food laid by in the colony's chests, and the fire its fuel would make.
    pub fn colony_stores(&self) -> (u32, u32) {
        let Some(colony) = &self.colony else { return (0, 0) };
        let kept = colony.chests.iter().filter_map(|p| self.chests.get(p)).flatten().flatten();
        kept.fold((0, colony.warmth), |(food, fire), s| match s.block {
            b if b.food().is_some() => (food + s.count, fire),
            Block::Wood | Block::CoalOre => (food, fire + 4 * s.count),
            Block::Planks => (food, fire + s.count),
            _ => (food, fire),
        })
    }

    /// Why nobody more would come just now, or None if someone would.
    pub fn no_room(&self) -> Option<String> {
        let colony = self.colony.as_ref()?;
        let mouths = colony.settlers.len() as u32 + 1;
        if colony.settlers.len() >= PEOPLE {
            Some("The colony is full".into())
        } else if self.free_beds.is_empty() {
            Some("Needs a spare bed under a roof with a lamp".into())
        } else if self.colony_stores().0 < LARDER * mouths {
            Some(format!("Needs {} food in chests by the board", LARDER * mouths))
        } else {
            None
        }
    }

    /// Looks over the ground round the board, if all of it is there to see.
    pub fn look_over(&mut self, terrain: &impl Terrain) {
        let Some(colony) = &mut self.colony else { return };
        let board = colony.board;
        let corners = [(-1, -1), (-1, 1), (1, -1), (1, 1), (0, 0)];
        if !corners.iter().all(|&(x, z)| terrain.loaded(board + IVec3::new(x, 0, z) * BEDS_WITHIN)) {
            return;
        }
        if terrain.block(board) != Block::JobBoard {
            self.colony = None;
            self.announce("Without its job board the colony breaks up".into());
            return;
        }
        let (mut beds, mut chests, mut crops) = (Vec::new(), Vec::new(), Vec::new());
        for y in -6..=10 {
            for z in -BEDS_WITHIN..=BEDS_WITHIN {
                for x in -BEDS_WITHIN..=BEDS_WITHIN {
                    let p = board + IVec3::new(x, y, z);
                    let block = terrain.block(p);
                    if block.bed_state().is_some_and(|(_, head)| !head) {
                        beds.push(p);
                    } else if x.abs().max(z.abs()) > CHESTS_WITHIN {
                        continue;
                    } else if block.base() == Block::Chest || block == Block::ChestOpen {
                        chests.push(p);
                    } else if block.crop().is_some() {
                        crops.push(block);
                    }
                }
            }
        }
        colony.chests = chests;
        colony.plots = colony::plots(crops.into_iter());
        let before = colony.settlers.len();
        colony.settlers.retain(|s| beds.contains(&s.bed));
        if colony.settlers.len() < before {
            colony.since = colony.day;
        }
        let gone = before - colony.settlers.len();
        let taken: Vec<IVec3> = colony.settlers.iter().map(|s| s.bed).collect();
        let homes: Vec<_> = self.guests.iter().filter_map(|g| g.home).chain(self.home).collect();
        self.free_beds = beds
            .into_iter()
            .filter(|&bed| !homes.contains(&bed) && !taken.contains(&bed) && fit_to_sleep(bed, terrain))
            .collect();
        if gone > 0 {
            self.announce("A settler lost their bed and left".into());
        }
    }

    /// The days go by for the colony, wherever the player is.
    pub(super) fn live_colony(&mut self, dt: f32, terrain: &impl Terrain) {
        self.colony_wait -= dt;
        if self.colony_wait <= 0.0 {
            self.colony_wait = LOOK;
            let near = self
                .colony
                .as_ref()
                .is_some_and(|c| self.feet().any(|p| (c.board.as_vec3() - p).with_y(0.0).length() < 48.0));
            if near {
                self.look_over(terrain);
            }
        }
        let today = self.air.day;
        let Some(colony) = &mut self.colony else { return };
        // A skipped season is not a month of meals.
        colony.day = colony.day.max(today.saturating_sub(7)).min(today);
        let (mut left, mut hungry) = (0, 0);
        while colony.day < today {
            let report = colony.work(&mut self.chests);
            left += report.left;
            hungry = report.hungry;
        }
        let a_year = colony.settled_a_year();
        if left > 0 {
            self.announce(format!("{left} left your colony for want of food or fire"));
        } else if hungry > 0 && self.colony_day != Some(today) {
            self.announce("Your colonists are going without".into());
        }
        self.colony_day = Some(today);
        if a_year {
            self.everyone(|s| s.notice(GameEvent::ColonyYear));
        }
    }

    /// Right button on a job board out in the wild.
    pub(super) fn open_colony(&mut self, board: IVec3, terrain: &impl Terrain) {
        match &self.colony {
            Some(c) if c.board != board && !c.settlers.is_empty() => {
                let c = c.board;
                self.say(format!("Your colony already stands at {}, {}", c.x, c.z));
                return;
            }
            Some(c) if c.board == board => {}
            _ => self.colony = Some(Colony::new(board, self.air.day)),
        }
        self.look_over(terrain);
        self.open_colony = true;
        self.cues.push((Cue::Pickup, None));
    }

    /// Takes in one more, if there is a bed and food for them.
    pub(super) fn invite(&mut self) -> bool {
        if let Some(why) = self.no_room() {
            self.say(why);
            return false;
        }
        let Some(colony) = &mut self.colony else { return false };
        let Some(bed) = self.free_beds.pop() else { return false };
        if colony.settlers.is_empty() {
            colony.since = colony.day;
        }
        colony.settlers.push(Settler { bed, job: Job::Farmer, hungry: 0 });
        self.notice(GameEvent::Settled);
        self.cues.push((Cue::Pickup, None));
        true
    }
}

/// Whether a bed is under a roof with a lamp near.
fn fit_to_sleep(bed: IVec3, terrain: &impl Terrain) -> bool {
    let roofed = (1..=6).any(|up| terrain.block(bed + IVec3::Y * up).is_solid());
    let lit =
        (-4..=4).any(|x| (-4..=4).any(|z| (-1..=3).any(|y| terrain.block(bed + IVec3::new(x, y, z)).emission() > 0)));
    roofed && lit
}
