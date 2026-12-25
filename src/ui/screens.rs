//! The menu screens.

use super::canvas::Canvas;
use super::catalogue::{ACROSS, DOWN};
use super::*;
use crate::game::SLOTS;

impl Canvas {
    pub(super) fn title_screen(&mut self, state: &UiState) {
        let u = self.unit;
        // Everything stands to one side, leaving the land in view.
        let x = (self.width * 0.07).round();
        let size = u * 5.0;
        let top = (self.height * 0.14).round();
        let name = "STRATAVALE";
        self.text(x, top, size, name, WHITE);
        self.strata(x, top + 9.0 * size, Self::text_width(name, size));
        self.text(x, top + 9.0 * size + 14.0 * u, u, "Dig in. Plant. Last the winter.", DIM);
        let mut entries = Vec::new();
        if let Some((name, _)) = state.worlds.first() {
            entries.push((format!("Continue: {name}"), Action::Continue));
        }
        entries.push(("Worlds".to_string(), Action::Worlds));
        entries.push(("Play on LAN".to_string(), Action::JoinGame));
        entries.push(("Settings".to_string(), Action::OpenSettings));
        entries.push(("Quit".to_string(), Action::Quit));
        let first = (self.height * 0.46).round();
        for (i, (label, action)) in entries.into_iter().enumerate() {
            let r = Rect { x, y: first + i as f32 * 25.0 * u, w: 180.0 * u, h: 21.0 * u };
            self.button(r, &label, action);
        }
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

    pub(super) fn join_screen(&mut self, state: &UiState) {
        let (u, lan) = (self.unit, state.lan);
        self.heading("Play on LAN");
        self.text_box(0, "Your name", &lan.name, "Player", Field::Player, lan.focus);
        for (i, game) in lan.found.iter().enumerate() {
            let label = match game.fits {
                true => format!("{} ({}/{})", game.world, game.players, crate::net::PLAYERS),
                false => format!("{} - other version", game.world),
            };
            self.menu_button(1 + i, &label, Action::JoinFound(i));
        }
        if lan.found.is_empty() {
            let (_, y) = self.row(2);
            self.centered(y, u, "Looking for games on your network...", DIM);
        }
        self.text_box(4, "Address", &lan.typed, "192.168.1.5", Field::Address, lan.focus);
        self.menu_button(5, if lan.calling { "Calling..." } else { "Join address" }, Action::Join);
        self.menu_button(6, "Back", Action::Back);
        let help = "To let others in, open a world, press Esc and choose Open to LAN";
        self.centered(self.height - 14.0 * u, u, help, DIM);
    }

    /// The names of other players over their heads.
    pub(super) fn names(&mut self, labels: &[Label]) {
        for label in labels {
            let size = if label.distance < 14.0 { self.unit } else { (self.unit * 0.5).max(1.0) };
            let (x, y) = (label.at.0 * self.width, label.at.1 * self.height);
            let width = Self::text_width(&label.name, size);
            let (left, top) = ((x - width / 2.0).round(), (y - 9.0 * size).round());
            let r = Rect { x: left - 2.0 * size, y: top - 2.0 * size, w: width + 4.0 * size, h: 11.0 * size };
            self.rect(r, SHADOW);
            self.text(left, top, size, &label.name, WHITE);
        }
    }

    pub(super) fn settings_screen(&mut self, state: &UiState) {
        self.heading("Settings");
        for (i, setting) in Setting::ALL.into_iter().enumerate() {
            let label = state.settings.label(setting);
            let r = self.cell(i);
            if setting.is_switch() {
                self.button(r, &label, Action::Adjust(setting, 1));
            } else {
                self.stepper(r, &label, setting);
            }
        }
        let count = Setting::ALL.len();
        self.button(self.cell(count), "Controls...", Action::Controls);
        self.menu_button(count / 2 + 2, "Back", Action::Back);
    }

    pub(super) fn controls_screen(&mut self, state: &UiState) {
        self.heading("Controls");
        for (i, bind) in Bind::ALL.into_iter().enumerate() {
            let waiting = state.rebinding == Some(bind);
            let key = if waiting { "press a key" } else { state.settings.keys.label(bind) };
            let r = self.cell(i);
            self.button(r, &format!("{}: {key}", bind.name()), Action::Rebind(bind));
            if waiting {
                self.rect(Rect { h: 2.0 * self.unit, ..r }, ACCENT);
            }
        }
        let rows = Bind::ALL.len().div_ceil(2);
        self.menu_button(rows, "Reset to defaults", Action::ResetKeys);
        self.menu_button(rows + 1, "Back", Action::Back);
    }

    pub(super) fn pause_screen(&mut self, state: &UiState) {
        let u = self.unit;
        let mode = state.session.mode;
        let lan = state.lan;
        let live = lan.guest || lan.address.is_some();
        // With others about, the world does not wait.
        self.heading(if live { "Menu" } else { "Paused" });
        self.menu_button(0, "Resume", Action::Resume);
        self.menu_button(1, "Settings", Action::OpenSettings);
        let mut row = 2;
        if !lan.guest {
            self.menu_button(row, &format!("Mode: {}", mode.name()), Action::ToggleMode);
            row += 1;
        }
        if mode == Mode::Creative && !lan.guest {
            let weather = format!("Weather: {}", state.weather.name());
            self.menu_button(row, &weather, Action::ToggleWeather);
            self.menu_button(row + 1, &format!("Time: {}", state.time_name), Action::SkipTime);
            let season = format!("Season: {}", state.session.air.season().name());
            self.menu_button(row + 2, &season, Action::NextSeason);
            row += 3;
        }
        self.menu_button(row, "Achievements", Action::Achievements);
        row += 1;
        if !live {
            self.menu_button(row, "Open to LAN", Action::OpenToLan);
            row += 1;
        }
        let leave = if lan.guest { "Leave the game" } else { "Save and quit to title" };
        self.menu_button(row, leave, Action::SaveAndQuit);
        if live {
            let (_, y) = self.row(row + 1);
            if let Some(address) = &lan.address {
                self.centered(y + 4.0 * u, u, &format!("Open on your network at {address}"), ACCENT);
            }
            self.centered(y + 16.0 * u, u, &format!("Playing: {}", lan.players.join(", ")), WHITE);
        }
        let keys = &state.settings.keys;
        let (bag, drop) = (keys.label(Bind::Inventory), keys.label(Bind::Drop));
        let help = if mode == Mode::Creative {
            format!("Fly: {} or Space twice.  Inventory: {bag}.  Drop: {drop}", keys.label(Bind::Fly))
        } else {
            format!("Backpack: {bag}.  Drop: {drop}.  Hold right mouse to eat")
        };
        self.centered(self.height - 14.0 * u, u, &help, DIM);
        if let Some(way) = state.session.compass.as_ref().filter(|w| !w.is_empty()) {
            self.centered(self.height - 26.0 * u, u, &format!("Another colony - {way}"), ACCENT);
        }
    }

    /// A chest or the hold of a cart or boat above the backpack; drag between
    /// them.
    pub(super) fn cargo_screen(&mut self, state: &UiState) {
        let u = self.unit;
        let session = state.session;
        let top = (self.height * 0.5 - 124.0 * u).round();
        let panel = Rect { x: (self.width / 2.0 - 132.0 * u).round(), y: top, w: 264.0 * u, h: 248.0 * u };
        self.window(panel);
        self.frame.panel = Some(panel);
        let (title, holds) = session.hold().unwrap_or(("Hold", 0));
        self.centered(top + 8.0 * u, u, &title.to_uppercase(), WHITE);
        let lifted = match state.dragging {
            Some(Drag::Slot(i)) => Some(i),
            _ => None,
        };
        let left = ((self.width - 9.0 * 24.0 * u - 8.0 * 3.0 * u) / 2.0).round();
        for i in 0..holds {
            let r = Rect {
                x: left + (i % 9) as f32 * 27.0 * u,
                y: top + (22.0 + (i / 9) as f32 * 27.0) * u,
                w: 24.0 * u,
                h: 24.0 * u,
            };
            let content = session.stack(SLOTS + i).map(|s| (s.block, Some(s.count)));
            self.slot(r, content, lifted == Some(SLOTS + i));
            self.frame.buttons.push((r, Action::Slot(SLOTS + i)));
        }
        self.centered(top + 106.0 * u, u, "Backpack", DIM);
        for row in 0..3 {
            let y = top + (118.0 + row as f32 * 27.0) * u;
            self.slot_row(y, HOTBAR * (row + 1), &session.inventory, true, lifted);
        }
        let selected = Some(session.inventory.selected);
        self.slot_row(top + 204.0 * u, 0, &session.inventory, true, lifted.or(selected));
        self.centered(top + 236.0 * u, u, "Drag to put in and take out", DIM);
        if let Some(Drag::Slot(i)) = state.dragging
            && let Some(stack) = session.stack(i)
        {
            let side = 20.0 * u;
            self.block_icon(self.mouse.0 - side / 2.0, self.mouse.1 - side / 2.0, side, stack.block);
        }
    }

    pub(super) fn inventory_screen(&mut self, state: &UiState) {
        let u = self.unit;
        let inventory = &state.session.inventory;
        let creative = state.session.mode == Mode::Creative;
        let tall = 200.0;
        let top = (self.height * 0.5 - tall / 2.0 * u).round();
        // Creative is wider, to take all its tabs.
        let half = if creative { 161.0 } else { 132.0 };
        let panel = Rect { x: (self.width / 2.0 - half * u).round(), y: top, w: 2.0 * half * u, h: tall * u };
        self.window(panel);
        self.frame.panel = Some(panel);
        let title = if creative { "SUPPLY DEPOT" } else { "BACKPACK" };
        self.centered(top + 8.0 * u, u, title, WHITE);
        let craft = Rect { x: panel.x + panel.w - 52.0 * u, y: top + 5.0 * u, w: 46.0 * u, h: 14.0 * u };
        self.button(craft, "Craft", Action::OpenCrafting);

        let row_y = |row: usize| top + (22.0 + row as f32 * 27.0) * u;
        let lifted = match state.dragging {
            Some(Drag::Slot(i)) => Some(i),
            _ => None,
        };
        let mut hovered = None;
        let hotbar_y = if creative {
            let left = ((self.width - 9.0 * 24.0 * u - 8.0 * 3.0 * u) / 2.0).round();
            for (i, tab) in ItemTab::ALL.into_iter().enumerate() {
                let r = Rect { x: panel.x + (6.0 + i as f32 * 38.6) * u, y: top + 22.0 * u, w: 37.0 * u, h: 15.0 * u };
                self.button(r, tab.name(), Action::ItemTab(tab));
                if tab == state.item_tab {
                    self.rect(Rect { y: r.y + r.h, h: 2.0 * u, ..r }, ACCENT);
                }
            }
            for (i, block) in state.item_tab.items().enumerate() {
                let (x, y) = ((i % ACROSS) as f32 * 27.0 * u, row_y(i / ACROSS) + 20.0 * u);
                let r = Rect { x: left + x, y, w: 24.0 * u, h: 24.0 * u };
                self.slot(r, Some((block, None)), false);
                self.frame.buttons.push((r, Action::Take(block)));
                if r.contains(self.mouse) {
                    hovered = Some(block);
                }
            }
            row_y(DOWN) + 24.0 * u
        } else {
            for row in 0..3 {
                self.slot_row(row_y(row), HOTBAR * (row + 1), inventory, true, lifted);
            }
            row_y(3) + 8.0 * u
        };
        self.slot_row(hotbar_y, 0, inventory, !creative, lifted.or(Some(inventory.selected)));

        if let Some(Action::Slot(i)) = self.frame.action_at(self.mouse) {
            hovered = inventory.slots.get(i).copied().flatten().map(|s| s.block);
        }
        let hint = match hovered {
            Some(block) => block.name(),
            None if creative => "Drag a block to your hotbar",
            None => "Drag items to move them, or out to drop",
        };
        self.centered(top + (tall - 12.0) * u, u, hint, DIM);

        // What is being dragged follows the pointer.
        let carried = match state.dragging {
            Some(Drag::Slot(i)) => inventory.slots[i].map(|s| s.block),
            Some(Drag::New(block)) => Some(block),
            None => None,
        };
        if let Some(block) = carried {
            let side = 20.0 * u;
            self.block_icon(self.mouse.0 - side / 2.0, self.mouse.1 - side / 2.0, side, block);
        }
    }
}
