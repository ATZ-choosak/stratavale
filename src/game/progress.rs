//! The tutorial checklist and achievements. Both only listen to what happens,
//! so the rest of the game does not need to know about them.

use crate::world::block::{Block, Tool};

/// Something worth noticing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameEvent {
    /// Picked up, and how many are now carried.
    Gathered(Block, u32),
    Crafted(Block),
    Ate,
    /// Under a roof after dark.
    Sheltered,
    /// Saw the morning after a night.
    Survived,
    /// An item went into lava.
    Burned,
    Tilled,
    Planted,
    /// A ripe crop was taken in.
    Harvested {
        winter: bool,
    },
    /// Lived to see the spring after a winter.
    WinterOver,
    /// An unhurt bear felled by one musket ball.
    CleanShot,
    /// Someone came to live in the player's colony.
    Settled,
    /// A year went by with nobody leaving it.
    ColonyYear,
    /// Flew a balloon up among the peaks.
    AboveMountains,
    /// Walked into a village.
    FoundVillage,
    /// Swam into a town of the sunken kingdom.
    FoundHold,
    /// Beat the last bandit of a camp.
    CampCleared,
}

pub struct Goal {
    pub text: &'static str,
    /// How to do it, with no key names in it.
    pub hint: &'static str,
    met: fn(GameEvent) -> bool,
}

/// The tutorial, in the order it is shown.
pub const GOALS: [Goal; 11] = [
    Goal {
        text: "Gather 4 wood",
        hint: "Hold left mouse on a tree trunk",
        met: |e| matches!(e, GameEvent::Gathered(Block::Wood, 4..)),
    },
    Goal {
        text: "Make a workbench",
        hint: "Wood to planks, planks to bench",
        met: |e| e == GameEvent::Crafted(Block::Workbench),
    },
    Goal {
        text: "Make a wooden pick",
        hint: "Place the bench and stand by it",
        met: |e| e == GameEvent::Crafted(Block::WoodPick),
    },
    Goal {
        text: "Dig 3 stone",
        hint: "Hold the pick and dig",
        met: |e| matches!(e, GameEvent::Gathered(Block::Stone, 3..)),
    },
    Goal {
        text: "Make torches",
        hint: "Coal ore, a stick, a workbench",
        met: |e| e == GameEvent::Crafted(Block::Torch),
    },
    Goal { text: "Be under a roof at night", hint: "Build walls and a roof", met: |e| e == GameEvent::Sheltered },
    Goal { text: "Eat something", hint: "Hunt, then hold right mouse", met: |e| e == GameEvent::Ate },
    Goal {
        text: "Find copper ore",
        hint: "Make a stone pick, search caves",
        met: |e| matches!(e, GameEvent::Gathered(Block::CopperOre, _)),
    },
    Goal { text: "Till soil with a hoe", hint: "Make a hoe, use it on grass", met: |e| e == GameEvent::Tilled },
    Goal { text: "Plant a crop", hint: "Seed hides in tall grass", met: |e| e == GameEvent::Planted },
    Goal {
        text: "Harvest a crop",
        hint: "Water nearby, wait till tall",
        met: |e| matches!(e, GameEvent::Harvested { .. }),
    },
];

pub struct Achievement {
    pub name: &'static str,
    pub text: &'static str,
    /// Not described until earned.
    pub hidden: bool,
    met: fn(GameEvent) -> bool,
}

const fn achievement(name: &'static str, text: &'static str, met: fn(GameEvent) -> bool) -> Achievement {
    Achievement { name, text, hidden: false, met }
}

/// Numbered in saved worlds, so new ones go at the end.
pub const ACHIEVEMENTS: [Achievement; 21] = [
    achievement("First night", "Live to see the morning", |e| e == GameEvent::Survived),
    achievement("A roof of my own", "Be under a roof at night", |e| e == GameEvent::Sheltered),
    achievement("Toolmaker", "Make your first tool", |e| matches!(e, GameEvent::Crafted(b) if b.tool().is_some())),
    achievement("Copper age", "Smelt a copper ingot", |e| e == GameEvent::Crafted(Block::CopperIngot)),
    achievement("Iron age", "Smelt an iron ingot", |e| e == GameEvent::Crafted(Block::IronIngot)),
    achievement(
        "Master miner",
        "Make an iron pick",
        |e| matches!(e, GameEvent::Crafted(b) if b.tool() == Some((Tool::Pick, 4))),
    ),
    achievement("Light from below", "Find a lumen crystal", |e| matches!(e, GameEvent::Gathered(Block::Lumen, _))),
    achievement("Good meal", "Eat some meat", |e| e == GameEvent::Ate),
    Achievement {
        name: "Too hot to hold",
        text: "Lose something to lava",
        hidden: true,
        met: |e| e == GameEvent::Burned,
    },
    achievement("First harvest", "Take in a ripe crop", |e| matches!(e, GameEvent::Harvested { .. })),
    achievement("Green fingers", "Harvest in the snow season", |e| e == GameEvent::Harvested { winter: true }),
    achievement("Summer again", "Live through the snow season", |e| e == GameEvent::WinterOver),
    achievement("One shot", "Fell a bear with a single ball", |e| e == GameEvent::CleanShot),
    achievement("On the road", "Build your first cart or boat", |e| {
        matches!(e, GameEvent::Crafted(Block::Cart | Block::Boat))
    }),
    achievement("Neighbours", "Find a colony", |e| e == GameEvent::FoundVillage),
    achievement("Law of the land", "Clear a bandit camp", |e| e == GameEvent::CampCleared),
    achievement("Not alone", "Have a first settler", |e| e == GameEvent::Settled),
    achievement("A year together", "No one leaves for a year", |e| e == GameEvent::ColonyYear),
    achievement("Above the peaks", "Fly a balloon over mountains", |e| e == GameEvent::AboveMountains),
    achievement("Pearl diver", "Bring up a pearl", |e| matches!(e, GameEvent::Gathered(Block::Pearl, _))),
    achievement("The sunken kingdom", "Swim into a drowned town", |e| e == GameEvent::FoundHold),
];

/// Seconds a new achievement stays on screen.
const SHOWN: f32 = 5.0;

#[derive(Default, Clone)]
pub struct Progress {
    /// One bit for each goal done.
    pub goals: u32,
    /// One bit for each achievement earned.
    pub earned: u32,
    /// The recipe kept on screen, named by what it makes.
    pub pinned: Option<Block>,
    /// Earned and waiting to be announced, with the time left for the first.
    news: Vec<usize>,
    news_time: f32,
}

impl Progress {
    /// Notes an event; true if an achievement was just earned.
    pub fn observe(&mut self, event: GameEvent) -> bool {
        for (i, goal) in GOALS.iter().enumerate() {
            if (goal.met)(event) {
                self.goals |= 1 << i;
            }
        }
        let before = self.earned;
        for (i, achievement) in ACHIEVEMENTS.iter().enumerate() {
            if self.earned & (1 << i) == 0 && (achievement.met)(event) {
                self.earned |= 1 << i;
                if self.news.is_empty() {
                    self.news_time = SHOWN;
                }
                self.news.push(i);
            }
        }
        self.earned != before
    }

    /// Announces what another machine says was earned.
    pub fn tell(&mut self, news: Option<usize>) {
        self.news = news.into_iter().filter(|&i| i < ACHIEVEMENTS.len()).collect();
        self.news_time = SHOWN;
    }

    pub fn tick(&mut self, dt: f32) {
        self.news_time -= dt;
        if self.news_time <= 0.0 && !self.news.is_empty() {
            self.news.remove(0);
            self.news_time = SHOWN;
        }
    }

    /// The achievement being announced.
    pub fn news(&self) -> Option<usize> {
        self.news.first().copied()
    }

    /// The first thing still to do.
    pub fn goal(&self) -> Option<usize> {
        (0..GOALS.len()).find(|i| self.goals & (1 << i) == 0)
    }

    pub fn has(&self, achievement: usize) -> bool {
        self.earned & (1 << achievement) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goals_can_be_done_in_any_order_and_achievements_only_once() {
        let mut p = Progress::default();
        assert_eq!(p.goal(), Some(0));
        assert!(p.observe(GameEvent::Ate));
        assert!(!p.observe(GameEvent::Ate));
        assert!(!p.observe(GameEvent::Gathered(Block::Wood, 3)));
        assert_eq!(p.goal(), Some(0));
        p.observe(GameEvent::Gathered(Block::Wood, 4));
        assert_eq!(p.goal(), Some(1));
        assert_eq!(p.news(), Some(7));
        p.tick(SHOWN + 0.1);
        assert_eq!(p.news(), None);
    }
}
