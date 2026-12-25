//! The player's own colony: who lives round their job board, what they do in a
//! day and what they use up. It works from what is in the colony's chests, so it
//! goes on while the player is far away.

use std::collections::HashMap;

use glam::IVec3;

use super::season::{SEASON_DAYS, Season};
use super::{Chest, Stack};
use crate::noise::hash;
use crate::world::block::Block;
#[cfg(test)]
use crate::world::crops::Crop;

/// The most people one colony holds.
pub const PEOPLE: usize = 10;
/// Days without food or fire before someone gives up and leaves.
const PATIENCE: u8 = 3;
/// A year, in days.
const YEAR: u32 = SEASON_DAYS * 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Farmer,
    Hunter,
    Miner,
    Cook,
    Crafter,
}

impl Job {
    pub const ALL: [Job; 5] = [Job::Farmer, Job::Hunter, Job::Miner, Job::Cook, Job::Crafter];

    pub fn name(self) -> &'static str {
        match self {
            Job::Farmer => "Farmer",
            Job::Hunter => "Hunter",
            Job::Miner => "Miner",
            Job::Cook => "Cook",
            Job::Crafter => "Crafter",
        }
    }

    /// How large the colony has to be before anyone takes this up.
    pub fn needs(self) -> Tier {
        match self {
            Job::Farmer | Job::Hunter => Tier::Camp,
            Job::Miner | Job::Cook => Tier::Village,
            Job::Crafter => Tier::Township,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Tier {
    Camp,
    Village,
    Township,
}

impl Tier {
    pub fn of(people: usize) -> Self {
        match people {
            0..3 => Tier::Camp,
            3..6 => Tier::Village,
            _ => Tier::Township,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Tier::Camp => "camp",
            Tier::Village => "village",
            Tier::Township => "township",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settler {
    /// The foot of their bed.
    pub bed: IVec3,
    pub job: Job,
    /// Days gone without food or fire.
    pub hungry: u8,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Colony {
    /// The job board it is run from.
    pub board: IVec3,
    /// The last day whose work has been done.
    pub day: u32,
    /// The day someone last left, or the first one came.
    pub since: u32,
    /// Fire left over from the last log put on.
    pub warmth: u32,
    pub settlers: Vec<Settler>,
    /// Where the colony's chests stood when last looked over.
    pub chests: Vec<IVec3>,
    /// What was growing on the plots, and how many cells of each.
    pub plots: Vec<(Block, u32)>,
}

/// What a day came to.
#[derive(Default, Debug, PartialEq)]
pub struct Report {
    pub left: usize,
    pub hungry: usize,
}

/// How much fire one piece makes; 0 for what does not burn.
fn burns(block: Block) -> u32 {
    match block {
        Block::Wood | Block::CoalOre => 4,
        Block::Planks => 1,
        _ => 0,
    }
}

/// What a cook makes of something raw.
fn cooked(block: Block) -> Option<Block> {
    match block {
        Block::Porkchop | Block::Beef | Block::BearMeat | Block::RawFish | Block::Venison | Block::RabbitMeat => {
            Some(Block::SmokedMeat)
        }
        Block::Potato => Some(Block::BakedPotato),
        _ => None,
    }
}

/// The colony's chests seen as one store.
pub struct Stores<'a> {
    pub places: &'a [IVec3],
    pub chests: &'a mut HashMap<IVec3, Chest>,
}

impl Stores<'_> {
    /// How many pieces are kept that `wanted` accepts.
    pub fn count(&self, wanted: impl Fn(Block) -> bool) -> u32 {
        let kept = self.places.iter().filter_map(|p| self.chests.get(p)).flatten().flatten();
        kept.filter(|s| wanted(s.block)).map(|s| s.count).sum()
    }

    /// Takes one piece that `wanted` accepts.
    fn take(&mut self, wanted: impl Fn(Block) -> bool) -> Option<Block> {
        for place in self.places {
            let Some(chest) = self.chests.get_mut(place) else { continue };
            for slot in chest.iter_mut() {
                if let Some(stack) = slot.filter(|s| wanted(s.block)) {
                    *slot = (stack.count > 1).then_some(Stack { count: stack.count - 1, ..stack });
                    return Some(stack.block);
                }
            }
        }
        None
    }

    /// Puts pieces away. What no chest has room for is left behind.
    fn put(&mut self, block: Block, mut count: u32) {
        for &place in self.places {
            if count == 0 {
                return;
            }
            let chest = self.chests.entry(place).or_insert([None; super::CHEST_SLOTS]);
            let like = chest.iter().position(|s| s.is_some_and(|s| s.block == block && s.count < 999));
            let Some(slot) = like.or_else(|| chest.iter().position(Option::is_none)) else { continue };
            let held = chest[slot].map_or(0, |s| s.count);
            let added = count.min(999 - held);
            chest[slot] = Some(Stack { block, count: held + added });
            count -= added;
        }
    }
}

/// Fire each person wants in a day.
pub fn fire_each(season: Season) -> u32 {
    if season == Season::Snow { 2 } else { 1 }
}

impl Colony {
    pub fn new(board: IVec3, day: u32) -> Self {
        Self { board, day, since: day, warmth: 0, settlers: Vec::new(), chests: Vec::new(), plots: Vec::new() }
    }

    pub fn tier(&self) -> Tier {
        Tier::of(self.settlers.len())
    }

    /// Gives a settler the next job the colony is large enough for.
    pub fn next_job(&mut self, index: usize) {
        let tier = self.tier();
        let Some(settler) = self.settlers.get_mut(index) else { return };
        let at = Job::ALL.iter().position(|&j| j == settler.job).unwrap_or(0);
        let next = (1..=Job::ALL.len()).map(|i| Job::ALL[(at + i) % Job::ALL.len()]).find(|j| j.needs() <= tier);
        settler.job = next.unwrap_or(settler.job);
    }

    /// Whether a whole year has gone by with nobody leaving.
    pub fn settled_a_year(&self) -> bool {
        !self.settlers.is_empty() && self.day >= self.since + YEAR
    }

    /// Does the next day: everyone well enough works, then everyone eats and
    /// sits by the fire.
    pub fn work(&mut self, chests: &mut HashMap<IVec3, Chest>) -> Report {
        self.day += 1;
        let day = self.day;
        let season = Season::of(day);
        // A township has its workshops, and gets half as much again done.
        let more = |n: u32| if self.tier() == Tier::Township { n + n / 2 } else { n };
        let mut stores = Stores { places: &self.chests, chests };

        // Gatherers first, so that the cook has something to work with.
        let mut hands: Vec<&Settler> = self.settlers.iter().filter(|s| s.hungry == 0).collect();
        hands.sort_by_key(|s| s.job as u8 >= Job::Cook as u8);
        let mut tilled = 0;
        for (i, settler) in hands.into_iter().enumerate() {
            let roll = hash(u64::from(day), i as i32, settler.bed.x, settler.bed.z);
            match settler.job {
                // Nothing grows in the open in the snow.
                Job::Farmer if season != Season::Snow => {
                    let cells: u32 = self.plots.iter().map(|&(_, n)| n).sum();
                    // Each farmer can look after sixteen cells nobody else has.
                    let share = cells.saturating_sub(tilled).min(16);
                    tilled += share;
                    let growing: Vec<Block> = self.plots.iter().map(|&(b, _)| b).collect();
                    for n in 0..more(share / 2) {
                        if let Some((crop, _)) =
                            growing.get((n + day) as usize % growing.len().max(1)).and_then(|b| b.crop())
                        {
                            stores.put(crop.produce(), 1);
                        }
                    }
                }
                Job::Farmer => {}
                Job::Hunter => {
                    let meat = [Block::Venison, Block::RabbitMeat, Block::Porkchop][(roll % 3) as usize];
                    stores.put(meat, more(if season == Season::Snow { 1 } else { 2 }));
                    if day.is_multiple_of(2) {
                        stores.put(Block::Hide, 1);
                    }
                }
                Job::Miner => {
                    stores.put(Block::CoalOre, more(2));
                    stores.put(Block::Stone, more(4));
                    stores.put(if day.is_multiple_of(3) { Block::IronOre } else { Block::CopperOre }, more(1));
                }
                Job::Cook => {
                    let mut lit = 0;
                    for _ in 0..more(6) {
                        if stores.count(|b| cooked(b).is_some()) == 0 {
                            break;
                        }
                        // One piece of fuel smokes three.
                        if lit == 0 {
                            if stores.take(|b| burns(b) > 0).is_none() {
                                break;
                            }
                            lit = 3;
                        }
                        lit -= 1;
                        if let Some(made) = stores.take(|b| cooked(b).is_some()).and_then(cooked) {
                            stores.put(made, 1);
                        }
                    }
                }
                Job::Crafter => {
                    let mut smelted = 0;
                    while smelted < more(4) {
                        let ore = |b| matches!(b, Block::CopperOre | Block::IronOre);
                        if stores.count(ore) == 0 || stores.take(|b| burns(b) > 0).is_none() {
                            break;
                        }
                        let ingot = match stores.take(ore) {
                            Some(Block::IronOre) => Block::IronIngot,
                            _ => Block::CopperIngot,
                        };
                        stores.put(ingot, 1);
                        smelted += 1;
                    }
                    // With no ore to smelt, the saw comes out.
                    for _ in 0..if smelted == 0 { more(4) } else { 0 } {
                        if stores.take(|b| b == Block::Wood).is_some() {
                            stores.put(Block::Planks, 4);
                        }
                    }
                }
            }
        }

        let mut report = Report::default();
        for settler in &mut self.settlers {
            let fed = stores.take(|b| b.food().is_some()).is_some();
            while self.warmth < fire_each(season) {
                // Coal before timber, and timber before anything sawn.
                let fuel = [Block::CoalOre, Block::Wood, Block::Planks].into_iter();
                let Some(log) = fuel.filter_map(|f| stores.take(|b| b == f)).next() else { break };
                self.warmth += burns(log);
            }
            let warm = self.warmth >= fire_each(season);
            if warm {
                self.warmth -= fire_each(season);
            }
            settler.hungry = if fed && warm { 0 } else { settler.hungry + 1 };
        }
        let before = self.settlers.len();
        self.settlers.retain(|s| s.hungry < PATIENCE);
        report.left = before - self.settlers.len();
        report.hungry = self.settlers.iter().filter(|s| s.hungry > 0).count();
        if report.left > 0 {
            self.since = day;
        }
        report
    }
}

/// What the plots grow, from the crop blocks found on them.
pub fn plots(found: impl Iterator<Item = Block>) -> Vec<(Block, u32)> {
    let mut cells: Vec<(Block, u32)> = Vec::new();
    for (crop, _) in found.filter_map(Block::crop) {
        let ripe = crop.block(crate::world::block::STAGES - 1);
        match cells.iter_mut().find(|c| c.0 == ripe) {
            Some(c) => c.1 += 1,
            None => cells.push((ripe, 1)),
        }
    }
    cells.sort_by_key(|c| c.0 as u16);
    cells
}

/// The crops a farmer can be asked to tend, for tests.
#[cfg(test)]
pub fn a_plot(crop: Crop, cells: u32) -> (Block, u32) {
    (crop.block(crate::world::block::STAGES - 1), cells)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::crops::Crop;

    /// A colony with one chest holding the given stacks.
    fn colony(jobs: &[Job], kept: &[(Block, u32)]) -> (Colony, HashMap<IVec3, Chest>) {
        let mut colony = Colony::new(IVec3::ZERO, 0);
        colony.chests.push(IVec3::X);
        for &job in jobs {
            colony.settlers.push(Settler { bed: IVec3::ZERO, job, hungry: 0 });
        }
        let mut chest = [None; super::super::CHEST_SLOTS];
        for (slot, &(block, count)) in chest.iter_mut().zip(kept) {
            *slot = Some(Stack { block, count });
        }
        (colony, HashMap::from([(IVec3::X, chest)]))
    }

    fn count(colony: &Colony, chests: &mut HashMap<IVec3, Chest>, block: Block) -> u32 {
        Stores { places: &colony.chests, chests }.count(|b| b == block)
    }

    #[test]
    fn a_day_eats_food_and_fuel_and_brings_in_work() {
        let (mut c, mut chests) = colony(&[Job::Miner, Job::Farmer], &[(Block::SmokedMeat, 10), (Block::Wood, 3)]);
        c.plots.push(a_plot(Crop::Potato, 8));
        let report = c.work(&mut chests);
        assert_eq!(report, Report::default());
        assert_eq!(count(&c, &mut chests, Block::Stone), 4);
        assert!(count(&c, &mut chests, Block::Potato) >= 2, "a meal may be one of them");
        let food = count(&c, &mut chests, Block::SmokedMeat) + count(&c, &mut chests, Block::Potato);
        assert_eq!(food, 10 + 4 - 2);
    }

    #[test]
    fn people_left_without_leave_after_three_days() {
        let (mut c, mut chests) = colony(&[Job::Farmer], &[]);
        for _ in 0..2 {
            assert_eq!(c.work(&mut chests).left, 0);
        }
        assert_eq!(c.work(&mut chests).left, 1);
        assert!(c.settlers.is_empty());
        assert_eq!(c.since, 3);
    }

    #[test]
    fn the_cook_and_the_crafter_turn_one_thing_into_another() {
        let (mut c, mut chests) = colony(
            &[Job::Cook, Job::Crafter],
            &[(Block::RabbitMeat, 3), (Block::CoalOre, 9), (Block::IronOre, 2), (Block::Potato, 9)],
        );
        c.work(&mut chests);
        assert_eq!(count(&c, &mut chests, Block::RabbitMeat), 0);
        assert_eq!(count(&c, &mut chests, Block::IronIngot), 2);
    }

    #[test]
    fn bigger_colonies_open_more_jobs() {
        let (mut c, _) = colony(&[Job::Farmer], &[]);
        c.next_job(0);
        c.next_job(0);
        assert_eq!(c.settlers[0].job, Job::Farmer, "a camp has only two");
        let (mut c, _) = colony(&[Job::Farmer; 6], &[]);
        for _ in 0..4 {
            c.next_job(0);
        }
        assert_eq!(c.settlers[0].job, Job::Crafter);
    }
}
