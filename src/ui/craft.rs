//! The recipe book, the achievements page and what they put on the HUD.

use super::canvas::Canvas;
use super::*;
use crate::game::craft::{Category, HEAT_PER_COAL, RECIPES, Recipe, where_found};
use crate::game::progress::{ACHIEVEMENTS, GOALS};
use crate::game::season::{SEASON_DAYS, Season};
use crate::game::{MADE_SHOWN, Made};

/// What the crafting screen is showing.
#[derive(Clone, Copy, Default)]
pub struct CraftView {
    pub category: Category,
    pub selected: usize,
    /// Only list what can be made right now.
    pub ready_only: bool,
}

const GOOD: Color = [150, 188, 92, 255];
const BAD: Color = [218, 96, 72, 255];
const BACKING: Color = [16, 13, 8, 180];

fn counted(recipe: &Recipe) -> String {
    match recipe.count {
        1 => recipe.out.name().to_string(),
        n => format!("{} x{n}", recipe.out.name()),
    }
}

/// Blinks three times a second while the news is fresh.
fn flashing(age: f32) -> bool {
    age < MADE_SHOWN * 0.6 && (age * 3.0).fract() < 0.65
}

/// Says what was made and where to look for it.
fn outcome(made: Made, bag_key: &str) -> (String, Color) {
    let what = counted(&RECIPES[made.recipe]);
    match made.slot {
        Some(slot) if slot < HOTBAR => (format!("Made {what} - hotbar slot {}", slot + 1), GOOD),
        Some(_) => (format!("Made {what} - in your backpack ({bag_key})"), GOOD),
        None => (format!("Could not make {what}: stay by the station, keep room"), BAD),
    }
}

/// Whether a recipe could be made this moment.
fn ready(recipe: &Recipe, session: &Session) -> bool {
    session.stations.has(recipe.station) && recipe.affordable(&session.inventory, session.heat)
}

impl Canvas {
    pub(super) fn crafting_screen(&mut self, state: &UiState) {
        let u = self.unit;
        let view = state.craft;
        let session = state.session;
        let panel = Rect {
            x: (self.width / 2.0 - 195.0 * u).round(),
            y: (self.height / 2.0 - 150.0 * u).round(),
            w: 390.0 * u,
            h: 300.0 * u,
        };
        let (left, top) = (panel.x, panel.y);
        self.window(panel);
        self.centered(top + 9.0 * u, u, "FIELD MANUAL", WHITE);

        // Each tab as wide as its name needs.
        let mut along = 8.0;
        for category in Category::ALL {
            let wide = category.name().len() as f32 * 6.0 + 8.0;
            let r = Rect { x: left + along * u, y: top + 22.0 * u, w: wide * u, h: 16.0 * u };
            along += wide + 2.0;
            self.button(r, category.name(), Action::CraftTab(category));
            if category == view.category {
                self.rect(Rect { y: r.y + r.h, h: 2.0 * u, ..r }, ACCENT);
            }
        }
        let filter = Rect { x: left + 316.0 * u, y: top + 22.0 * u, w: 66.0 * u, h: 16.0 * u };
        self.button(filter, if view.ready_only { "Ready only" } else { "Show all" }, Action::CraftReady);

        let listed = RECIPES
            .iter()
            .enumerate()
            .filter(|(_, r)| r.category == view.category && (!view.ready_only || ready(r, session)));
        // A long list is set closer, to stay clear of the work below it.
        let listed: Vec<_> = listed.collect();
        let (across, step) = if listed.len() > 12 { (6, 21.5) } else { (4, 32.0) };
        for (n, (index, recipe)) in listed.into_iter().enumerate() {
            let r = Rect {
                x: left + (10.0 + (n % across) as f32 * step) * u,
                y: top + (48.0 + (n / across) as f32 * step) * u,
                w: (step - if across == 4 { 4.0 } else { 1.5 }) * u,
                h: (step - if across == 4 { 4.0 } else { 1.5 }) * u,
            };
            self.slot(r, Some((recipe.out, None)), index == view.selected);
            if ready(recipe, session) {
                self.rect(Rect { y: r.y + r.h - 2.0 * u, h: 2.0 * u, ..r }, GOOD);
            }
            self.frame.buttons.push((r, Action::Recipe(index)));
        }

        let Some(recipe) = RECIPES.get(view.selected) else { return };
        let x = left + 148.0 * u;
        self.text(x, top + 48.0 * u, u, &counted(recipe), ACCENT);
        let near = session.stations.has(recipe.station);
        let station =
            if near { recipe.station.name().to_string() } else { format!("{} (not near)", recipe.station.name()) };
        self.text(x, top + 60.0 * u, u, &station, if near { DIM } else { BAD });

        let mut y = top + 76.0 * u;
        let mut row = |c: &mut Canvas, block: Block, amount: String, enough: bool, from: &str| {
            c.block_icon(x, y, 18.0 * u, block);
            c.text(x + 24.0 * u, y, u, &format!("{} {amount}", block.name()), if enough { GOOD } else { BAD });
            c.text(x + 24.0 * u, y + 10.0 * u, u, from, DIM);
            y += 26.0 * u;
        };
        for &(block, needed) in recipe.needs {
            let has = session.inventory.count(block);
            row(self, block, format!("{has}/{needed}"), has >= needed, where_found(block));
        }
        if recipe.smelts() {
            let coal = session.inventory.count(Block::CoalOre);
            let amount = format!("(1 per {HEAT_PER_COAL})");
            let from = format!("Heat left: {}. You have {coal}", session.heat);
            row(self, Block::CoalOre, amount, coal > 0 || session.heat > 0, &from);
        }

        let craft = Rect { x, y: top + 204.0 * u, w: 110.0 * u, h: 20.0 * u };
        let busy = session.making.is_some();
        self.button(craft, if busy { "Cancel" } else { "Craft" }, Action::Craft);
        if !busy && !ready(recipe, session) {
            self.rect(craft, [0, 0, 0, 120]);
        }
        let pinned = session.progress.pinned == Some(recipe.out);
        let pin = Rect { x: x + 118.0 * u, w: 110.0 * u, ..craft };
        self.button(pin, if pinned { "Unpin" } else { "Pin to screen" }, Action::Pin);
        self.workshop(state, left, top);
        let bag = state.settings.keys.label(Bind::Inventory);
        let (line, color) = match (session.making, session.made) {
            (Some(making), _) => (format!("Making {}...", counted(&RECIPES[making.recipe])), WHITE),
            (None, Some(made)) => outcome(made, bag),
            _ => ("Right click a workbench, furnace or anvil to open this".to_string(), DIM),
        };
        self.centered(top + 244.0 * u, u, &line, color);
        // The hotbar, with the new arrival flashing.
        let arrived = session.made.filter(|m| flashing(m.age)).and_then(|m| m.slot);
        for (i, slot) in session.inventory.slots.iter().take(HOTBAR).enumerate() {
            let r = Rect { x: left + (75.0 + i as f32 * 27.0) * u, y: top + 262.0 * u, w: 24.0 * u, h: 24.0 * u };
            let content = slot.map(|s| (s.block, Some(s.count)));
            self.slot(r, content, arrived == Some(i));
        }
    }

    /// The ingredients travelling into the thing being made.
    fn workshop(&mut self, state: &UiState, left: f32, top: f32) {
        let u = self.unit;
        let session = state.session;
        let (recipe, done) = match (session.making, session.made) {
            (Some(making), _) => {
                let recipe = &RECIPES[making.recipe];
                (recipe, (making.done / recipe.seconds()).min(1.0))
            }
            (None, Some(made)) if made.slot.is_some() => (&RECIPES[made.recipe], 1.0),
            _ => return,
        };
        let result = Rect { x: left + 96.0 * u, y: top + 140.0 * u, w: 34.0 * u, h: 34.0 * u };
        self.rect(result, SLOT);
        if done < 1.0 {
            // One ingredient after another slides across.
            for (i, &(block, _)) in recipe.needs.iter().enumerate() {
                let along = (done * 4.0 + i as f32 / recipe.needs.len() as f32).fract();
                self.block_icon(left + (14.0 + along * 66.0) * u, top + 148.0 * u, 18.0 * u, block);
            }
            self.block_icon(result.x + 7.0 * u, result.y + 7.0 * u, 20.0 * u, recipe.out);
            self.rect(Rect { y: result.y + result.h * done, h: result.h * (1.0 - done), ..result }, BACKING);
        } else {
            // It pops out, then settles.
            let age = session.made.map_or(0.0, |m| m.age);
            let size = (26.0 + 14.0 * (1.0 - age * 3.0).max(0.0)) * u;
            let middle = 17.0 * u;
            self.block_icon(result.x + middle - size / 2.0, result.y + middle - size / 2.0, size, recipe.out);
        }
        let bar = Rect { x: left + 10.0 * u, y: top + 184.0 * u, w: 124.0 * u, h: 8.0 * u };
        self.rect(bar, BACKING);
        self.rect(Rect { w: bar.w * done, ..bar }, if done < 1.0 { ACCENT } else { GOOD });
        let percent = if done < 1.0 { format!("{}%", (done * 100.0) as u32) } else { "Done!".to_string() };
        self.text(left + 10.0 * u, top + 197.0 * u, u, &percent, WHITE);
    }

    pub(super) fn achievements_screen(&mut self, state: &UiState) {
        let u = self.unit;
        let progress = &state.session.progress;
        self.centered(8.0 * u, u * 2.0, "Achievements", WHITE);
        let count = progress.earned.count_ones();
        self.centered(26.0 * u, u, &format!("{count} of {}", ACHIEVEMENTS.len()), DIM);
        for (i, achievement) in ACHIEVEMENTS.iter().enumerate() {
            let rows = ACHIEVEMENTS.len().div_ceil(2);
            let x = (self.width / 2.0 + if i < rows { -214.0 } else { 4.0 } * u).round();
            let y = (39.0 + (i % rows) as f32 * 24.0) * u;
            let got = progress.has(i);
            self.plate(Rect { x, y, w: 210.0 * u, h: 23.0 * u }, PANEL, if got { ACCENT } else { EDGE });
            self.rect(
                Rect { x: x + 6.0 * u, y: y + 6.0 * u, w: 12.0 * u, h: 12.0 * u },
                if got { ACCENT } else { SLOT },
            );
            let secret = achievement.hidden && !got;
            let name = if secret { "???" } else { achievement.name };
            let text = if secret { "Hidden until earned" } else { achievement.text };
            self.text(x + 26.0 * u, y + 3.0 * u, u, name, if got { WHITE } else { DIM });
            self.text(x + 26.0 * u, y + 13.0 * u, u, text, DIM);
        }
        let back = Rect { x: (self.width / 2.0 - 60.0 * u).round(), y: 306.0 * u, w: 120.0 * u, h: 20.0 * u };
        self.button(back, "Back", Action::Back);
    }

    /// A craft going on, or just finished, above the hotbar.
    fn craft_news(&mut self, state: &UiState) {
        let u = self.unit;
        let session = state.session;
        let y = self.height - 92.0 * u;
        if let Some(making) = session.making {
            let recipe = &RECIPES[making.recipe];
            let line = format!("Making {}", counted(recipe));
            self.centered(y - 10.0 * u, u, &line, WHITE);
            let bar = Rect { x: (self.width / 2.0 - 60.0 * u).round(), y, w: 120.0 * u, h: 6.0 * u };
            self.rect(bar, BACKING);
            self.rect(Rect { w: bar.w * (making.done / recipe.seconds()).min(1.0), ..bar }, ACCENT);
        } else if let Some(made) = session.made {
            let (line, color) = outcome(made, state.settings.keys.label(Bind::Inventory));
            self.centered(y - 4.0 * u, u, &line, color);
            if let Some(slot) = made.slot.filter(|&s| s < HOTBAR && flashing(made.age)) {
                let left = ((self.width - 240.0 * u) / 2.0).round();
                let r = Rect { x: left + slot as f32 * 27.0 * u, y: self.height - 30.0 * u, w: 24.0 * u, h: 24.0 * u };
                for edge in [
                    Rect { y: r.y - 2.0 * u, h: 2.0 * u, ..r },
                    Rect { y: r.y + r.h, h: 2.0 * u, ..r },
                    Rect { x: r.x - 2.0 * u, w: 2.0 * u, ..r },
                    Rect { x: r.x + r.w, w: 2.0 * u, ..r },
                ] {
                    self.rect(edge, ACCENT);
                }
            }
        }
    }

    /// The checklist, the pinned recipe, news and hints over the game.
    pub(super) fn guidance(&mut self, state: &UiState) {
        let u = self.unit;
        let session = state.session;
        let progress = &session.progress;
        if let Some(i) = progress.news() {
            let line = format!("Achievement: {}", ACHIEVEMENTS[i].name);
            let width = Self::text_width(&line, u) + 16.0 * u;
            let r = Rect { x: ((self.width - width) / 2.0).round(), y: 54.0 * u, w: width, h: 18.0 * u };
            self.plate(r, PANEL, ACCENT);
            self.centered(r.y + 6.0 * u, u, &line, WHITE);
        }
        self.craft_news(state);
        if let Some((note, _)) = &session.note {
            self.centered(38.0 * u, u, note, ACCENT);
        }
        let day = session.air.day;
        let season = session.air.season();
        let today = Season::day_in(day);
        let name = season.name().to_uppercase();
        let w = (Self::text_width(&name, u) + 20.0 * u).max(88.0 * u);
        let card = Rect { x: ((self.width - w) / 2.0).round(), y: 4.0 * u, w, h: 25.0 * u };
        self.plate(card, PANEL, EDGE);
        let tint = match season {
            Season::Summer => [226, 164, 60, 255],
            Season::Rainy => [104, 150, 180, 255],
            Season::Cool => [140, 176, 100, 255],
            Season::Snow => [196, 214, 224, 255],
        };
        self.centered(card.y + 5.0 * u, u, &name, tint);
        for i in 0..SEASON_DAYS {
            let x = (self.width / 2.0 + (i as f32 * 9.0 - SEASON_DAYS as f32 * 4.5) * u).round();
            let color = if i < today { tint } else { [92, 84, 62, 255] };
            self.rect(Rect { x, y: card.y + 16.0 * u, w: 7.0 * u, h: 3.0 * u }, color);
        }
        if session.mode != Mode::Survival {
            return;
        }
        if state.settings.tutorial
            && let Some(i) = progress.goal()
        {
            let goal = &GOALS[i];
            self.plate(Rect { x: 6.0 * u, y: 6.0 * u, w: 196.0 * u, h: 42.0 * u }, PAPER, INK);
            self.rect(Rect { x: 90.0 * u, y: 3.0 * u, w: 26.0 * u, h: 6.0 * u }, [150, 130, 90, 210]);
            let title = format!("Goal {} of {}", i + 1, GOALS.len());
            self.glyphs(12.0 * u, 12.0 * u, u, &title, [150, 76, 32, 255]);
            self.glyphs(12.0 * u, 23.0 * u, u, goal.text, INK);
            self.glyphs(12.0 * u, 35.0 * u, u, goal.hint, [104, 90, 66, 255]);
        }
        if let Some(recipe) = progress.pinned.and_then(recipe_for).map(|i| &RECIPES[i]) {
            let (w, x) = (150.0 * u, self.width - 156.0 * u);
            let h = (18.0 + recipe.needs.len() as f32 * 12.0) * u;
            self.plate(Rect { x, y: 6.0 * u, w, h }, PAPER, INK);
            self.glyphs(x + 6.0 * u, 11.0 * u, u, recipe.out.name(), [150, 76, 32, 255]);
            for (row, &(block, needed)) in recipe.needs.iter().enumerate() {
                let has = session.inventory.count(block);
                let line = format!("{} {}/{needed}", block.name(), has.min(needed));
                let color = if has >= needed { [70, 110, 40, 255] } else { INK };
                self.glyphs(x + 6.0 * u, (23.0 + row as f32 * 12.0) * u, u, &line, color);
            }
        }
        if let Some(tier) = state.missing_pick {
            let pick = ["", "a wooden pick", "a stone pick", "a copper pick", "an iron pick"][tier as usize];
            self.centered(self.height / 2.0 + 18.0 * u, u, &format!("Needs {pick}"), BAD);
        }
    }
}
