//! The menu screens.

use super::canvas::Canvas;
use super::*;

impl Canvas {
    pub(super) fn title_screen(&mut self, state: &UiState) {
        self.centered(self.height * 0.11, self.unit * 5.0, "STRATAVALE", WHITE);
        let mut row = 1;
        if let Some((name, _)) = state.worlds.first() {
            self.menu_button(row, &format!("Continue: {name}"), Action::Continue);
            row += 1;
        }
        self.menu_button(row, "Worlds", Action::Worlds);
        self.menu_button(row + 1, "Settings", Action::OpenSettings);
        self.menu_button(row + 2, "Quit", Action::Quit);
    }

    pub(super) fn worlds_screen(&mut self, state: &UiState) {
        let u = self.unit;
        self.heading("Worlds");
        let pages = state.worlds.len().div_ceil(WORLDS_PER_PAGE).max(1);
        let page = state.page.min(pages - 1);
        for (row, (i, (name, mode))) in
            state.worlds.iter().enumerate().skip(page * WORLDS_PER_PAGE).take(WORLDS_PER_PAGE).enumerate()
        {
            let (x, y) = self.row(row);
            let play = Rect { x: x - 30.0 * u, y, w: 190.0 * u, h: 20.0 * u };
            let kind = if *mode == Mode::Creative { "C" } else { "S" };
            self.button(play, &format!("{name} ({kind})"), Action::Load(i));
            let delete = Rect { x: x + 164.0 * u, y, w: 46.0 * u, h: 20.0 * u };
            let armed = state.armed == Some(i);
            self.button(delete, if armed { "Sure?" } else { "Delete" }, Action::Delete(i));
            if armed {
                self.rect(Rect { h: 2.0 * u, ..delete }, DANGER);
            }
        }
        if state.worlds.is_empty() {
            let (_, y) = self.row(1);
            self.centered(y, u, "No saved worlds yet", DIM);
        }
        if pages > 1 {
            let (x, y) = self.row(5);
            self.button(Rect { x, y, w: 40.0 * u, h: 20.0 * u }, "<", Action::Page(-1));
            self.button(Rect { x: x + 140.0 * u, y, w: 40.0 * u, h: 20.0 * u }, ">", Action::Page(1));
            self.centered(y + 6.5 * u, u, &format!("Page {} / {pages}", page + 1), WHITE);
        }
        self.menu_button(6, "Create new world", Action::NewForm);
        self.menu_button(7, "Back", Action::Back);
    }

    pub(super) fn create_screen(&mut self, state: &UiState) {
        let form = state.form;
        self.heading("New world");
        self.text_box(1, "Name", &form.name, "My world", Field::Name, form.focus);
        self.text_box(2, "Seed", &form.seed, "Random", Field::Seed, form.focus);
        self.menu_button(3, &format!("Game mode: {}", form.mode.name()), Action::FormMode);
        self.menu_button(5, "Create world", Action::Create);
        self.menu_button(6, "Back", Action::Back);
    }

    pub(super) fn settings_screen(&mut self, state: &UiState) {
        self.heading("Settings");
        for (row, setting) in Setting::ALL.into_iter().enumerate() {
            let label = state.settings.label(setting);
            if setting.is_switch() {
                self.menu_button(row, &label, Action::Adjust(setting, 1));
            } else {
                self.stepper(row, &label, setting);
            }
        }
        self.menu_button(Setting::ALL.len(), "Back", Action::Back);
    }

    pub(super) fn pause_screen(&mut self, state: &UiState) {
        let u = self.unit;
        let mode = state.session.mode;
        self.heading("Paused");
        self.menu_button(0, "Resume", Action::Resume);
        self.menu_button(1, "Settings", Action::OpenSettings);
        self.menu_button(2, &format!("Mode: {}", mode.name()), Action::ToggleMode);
        let mut row = 3;
        if mode == Mode::Creative {
            let weather = format!("Weather: {}", state.weather.name());
            self.menu_button(row, &weather, Action::ToggleWeather);
            self.menu_button(row + 1, &format!("Time: {}", state.time_name), Action::SkipTime);
            row += 2;
        }
        self.menu_button(row, "Save and quit to title", Action::SaveAndQuit);
        let help = if mode == Mode::Creative {
            "Fly: F or Space twice.  Inventory: I"
        } else {
            "Hold left mouse to mine.  Backpack: I"
        };
        self.centered(self.height - 14.0 * u, u, help, DIM);
    }

    pub(super) fn inventory_screen(&mut self, state: &UiState) {
        let u = self.unit;
        let inventory = &state.session.inventory;
        let creative = state.session.mode == Mode::Creative;
        let top = (self.height * 0.5 - 90.0 * u).round();
        let panel = Rect { x: (self.width / 2.0 - 132.0 * u).round(), y: top, w: 264.0 * u, h: 180.0 * u };
        self.rect(panel, PANEL);
        let title = if creative { "All blocks" } else { "Backpack" };
        self.centered(top + 8.0 * u, u, title, WHITE);

        let row_y = |row: usize| top + (24.0 + row as f32 * 27.0) * u;
        let mut hovered = None;
        if creative {
            let (side, gap) = (24.0 * u, 3.0 * u);
            let left = ((self.width - 9.0 * side - 8.0 * gap) / 2.0).round();
            for (i, &block) in Block::ITEMS.iter().enumerate() {
                let r = Rect { x: left + (i % 9) as f32 * (side + gap), y: row_y(i / 9), w: side, h: side };
                self.slot(r, Some((block, None)), false);
                self.frame.buttons.push((r, Action::Take(block)));
                if r.contains(self.mouse) {
                    hovered = Some(block);
                }
            }
            self.slot_row(row_y(3) + 8.0 * u, 0, inventory, false, Some(inventory.selected));
        } else {
            for row in 0..3 {
                self.slot_row(row_y(row), HOTBAR * (row + 1), inventory, true, state.held_slot);
            }
            let marked = state.held_slot.or(Some(inventory.selected));
            self.slot_row(row_y(3) + 8.0 * u, 0, inventory, true, marked);
        }

        if let Some(Action::Slot(i)) = self.frame.action_at(self.mouse) {
            hovered = inventory.slots.get(i).copied().flatten().map(|s| s.block);
        }
        let hint = match hovered {
            Some(block) => block.name(),
            None if creative => "Click a block to put it in your hotbar",
            None => "Click two slots to swap them",
        };
        self.centered(top + 166.0 * u, u, hint, DIM);
    }
}
