//! The recipe book, the achievements page and what they put on the HUD.

use super::canvas::Canvas;
use super::*;
use crate::game::craft::{Category, HEAT_PER_COAL, RECIPES, Recipe, where_found};
use crate::game::progress::{ACHIEVEMENTS, GOALS};

/// What the crafting screen is showing.
#[derive(Clone, Copy, Default)]
pub struct CraftView {
    pub category: Category,
    pub selected: usize,
    /// Only list what can be made right now.
    pub ready_only: bool,
}

const GOOD: Color = [128, 214, 120, 255];
const BAD: Color = [236, 112, 100, 255];
const BACKING: Color = [10, 18, 26, 170];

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
            y: (self.height / 2.0 - 128.0 * u).round(),
            w: 390.0 * u,
            h: 256.0 * u,
        };
        let (left, top) = (panel.x, panel.y);
        self.rect(panel, PANEL);
        self.centered(top + 8.0 * u, u, "Recipe book", WHITE);

        for (i, category) in Category::ALL.into_iter().enumerate() {
            let r = Rect { x: left + (10.0 + i as f32 * 74.0) * u, y: top + 22.0 * u, w: 70.0 * u, h: 16.0 * u };
            self.button(r, category.name(), Action::CraftTab(category));
            if category == view.category {
                self.rect(Rect { y: r.y + r.h, h: 2.0 * u, ..r }, ACCENT);
            }
        }
        let filter = Rect { x: left + 280.0 * u, y: top + 22.0 * u, w: 100.0 * u, h: 16.0 * u };
        self.button(filter, if view.ready_only { "Ready only" } else { "Show all" }, Action::CraftReady);

        let listed = RECIPES
            .iter()
            .enumerate()
            .filter(|(_, r)| r.category == view.category && (!view.ready_only || ready(r, session)));
        for (n, (index, recipe)) in listed.enumerate() {
            let r = Rect {
                x: left + (10.0 + (n % 4) as f32 * 32.0) * u,
                y: top + (48.0 + (n / 4) as f32 * 32.0) * u,
                w: 28.0 * u,
                h: 28.0 * u,
            };
            self.slot(r, Some((recipe.out, None)), index == view.selected);
            if ready(recipe, session) {
                self.rect(Rect { y: r.y + r.h - 2.0 * u, h: 2.0 * u, ..r }, GOOD);
            }
            self.frame.buttons.push((r, Action::Recipe(index)));
        }

        let Some(recipe) = RECIPES.get(view.selected) else { return };
        let x = left + 148.0 * u;
        let made = match recipe.count {
            1 => recipe.out.name().to_string(),
            n => format!("{} x{n}", recipe.out.name()),
        };
        self.text(x, top + 48.0 * u, u, &made, ACCENT);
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
        self.button(craft, "Craft", Action::Craft);
        if !ready(recipe, session) {
            self.rect(craft, [0, 0, 0, 120]);
        }
        let pinned = session.progress.pinned == Some(recipe.out);
        let pin = Rect { x: x + 118.0 * u, w: 110.0 * u, ..craft };
        self.button(pin, if pinned { "Unpin" } else { "Pin to screen" }, Action::Pin);
        self.centered(top + 238.0 * u, u, "Right click a workbench, furnace or anvil to open this", DIM);
    }

    pub(super) fn achievements_screen(&mut self, state: &UiState) {
        let u = self.unit;
        let progress = &state.session.progress;
        self.centered(8.0 * u, u * 2.0, "Achievements", WHITE);
        let count = progress.earned.count_ones();
        self.centered(26.0 * u, u, &format!("{count} of {}", ACHIEVEMENTS.len()), DIM);
        let x = (self.width / 2.0 - 150.0 * u).round();
        for (i, achievement) in ACHIEVEMENTS.iter().enumerate() {
            let y = (40.0 + i as f32 * 29.0) * u;
            let got = progress.has(i);
            self.rect(Rect { x, y, w: 300.0 * u, h: 26.0 * u }, PANEL);
            self.rect(
                Rect { x: x + 6.0 * u, y: y + 7.0 * u, w: 12.0 * u, h: 12.0 * u },
                if got { ACCENT } else { SLOT },
            );
            let secret = achievement.hidden && !got;
            let name = if secret { "???" } else { achievement.name };
            let text = if secret { "Hidden until earned" } else { achievement.text };
            self.text(x + 26.0 * u, y + 4.0 * u, u, name, if got { WHITE } else { DIM });
            self.text(x + 26.0 * u, y + 15.0 * u, u, text, DIM);
        }
        let back = Rect { x: (self.width / 2.0 - 60.0 * u).round(), y: 306.0 * u, w: 120.0 * u, h: 20.0 * u };
        self.button(back, "Back", Action::Back);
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
            self.rect(r, PANEL);
            self.rect(Rect { h: 2.0 * u, ..r }, ACCENT);
            self.centered(r.y + 6.0 * u, u, &line, WHITE);
        }
        if session.mode != Mode::Survival {
            return;
        }
        if state.settings.tutorial
            && let Some(i) = progress.goal()
        {
            let goal = &GOALS[i];
            self.rect(Rect { x: 6.0 * u, y: 6.0 * u, w: 196.0 * u, h: 42.0 * u }, BACKING);
            let title = format!("Goal {} of {}", i + 1, GOALS.len());
            self.text(12.0 * u, 11.0 * u, u, &title, ACCENT);
            self.text(12.0 * u, 23.0 * u, u, goal.text, WHITE);
            self.text(12.0 * u, 35.0 * u, u, goal.hint, DIM);
        }
        if let Some(recipe) = progress.pinned.and_then(recipe_for).map(|i| &RECIPES[i]) {
            let (w, x) = (150.0 * u, self.width - 156.0 * u);
            let h = (18.0 + recipe.needs.len() as f32 * 12.0) * u;
            self.rect(Rect { x, y: 6.0 * u, w, h }, BACKING);
            self.text(x + 6.0 * u, 11.0 * u, u, recipe.out.name(), ACCENT);
            for (row, &(block, needed)) in recipe.needs.iter().enumerate() {
                let has = session.inventory.count(block);
                let line = format!("{} {}/{needed}", block.name(), has.min(needed));
                let color = if has >= needed { GOOD } else { WHITE };
                self.text(x + 6.0 * u, (23.0 + row as f32 * 12.0) * u, u, &line, color);
            }
        }
        if let Some(tier) = state.missing_pick {
            let pick = ["", "a wooden pick", "a stone pick", "a copper pick", "an iron pick"][tier as usize];
            self.centered(self.height / 2.0 + 18.0 * u, u, &format!("Needs {pick}"), BAD);
        }
    }
}
