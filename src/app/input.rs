//! What the keyboard, mouse and menu buttons do.

use super::*;

impl App {
    pub(super) fn adjust(&mut self, setting: Setting, step: i32) {
        self.settings.adjust(setting, step);
        self.world.radius = self.settings.distance;
        if setting == Setting::Vsync
            && let Some(graphics) = &mut self.graphics
        {
            graphics.config.present_mode = present_mode(self.settings.vsync);
            graphics.configure();
        }
        if let Err(e) = self.store.write_settings(&self.settings) {
            self.message = format!("Could not save settings: {e}");
        }
    }

    pub(super) fn back(&mut self) {
        match self.screen {
            Screen::Worlds => self.set_screen(Screen::Title),
            Screen::Create => self.set_screen(Screen::Worlds),
            Screen::Settings => self.set_screen(self.settings_return),
            Screen::Paused | Screen::Inventory => self.set_screen(Screen::Playing),
            Screen::Playing => self.set_screen(Screen::Paused),
            Screen::Title | Screen::Dead => {}
        }
    }

    pub(super) fn act(&mut self, action: Action, event_loop: &ActiveEventLoop) {
        // Any other click cancels a pending delete.
        if !matches!(action, Action::Delete(_)) {
            self.armed = None;
        }
        self.click();
        match action {
            Action::Continue => {
                if let Some((dir, _)) = self.worlds.first() {
                    self.load(dir.clone());
                }
            }
            Action::Worlds => {
                self.worlds = self.store.list();
                self.page = 0;
                self.set_screen(Screen::Worlds);
            }
            Action::NewForm => {
                self.form = CreateForm::default();
                self.set_screen(Screen::Create);
            }
            Action::OpenSettings => {
                self.settings_return = self.screen;
                self.set_screen(Screen::Settings);
            }
            Action::Back => self.back(),
            Action::Quit => event_loop.exit(),
            Action::Load(i) => {
                if let Some((dir, _)) = self.worlds.get(i) {
                    self.load(dir.clone());
                }
            }
            Action::Delete(i) => {
                if self.armed == Some(i) {
                    self.armed = None;
                    if let Some((dir, _)) = self.worlds.get(i)
                        && let Err(e) = self.store.delete(dir)
                    {
                        self.message = format!("Could not delete: {e}");
                    }
                    self.worlds = self.store.list();
                } else {
                    self.armed = Some(i);
                }
            }
            Action::Page(step) => {
                let pages = self.worlds.len().div_ceil(WORLDS_PER_PAGE).max(1) as i32;
                self.page = (self.page as i32 + step).rem_euclid(pages) as usize;
            }
            Action::Focus(field) => self.form.focus = field,
            Action::FormMode => {
                self.form.mode = match self.form.mode {
                    Mode::Survival => Mode::Creative,
                    Mode::Creative => Mode::Survival,
                };
            }
            Action::Create => self.create_world(),
            Action::Resume => self.set_screen(Screen::Playing),
            Action::ToggleMode => {
                let next = match self.session.mode {
                    Mode::Survival => Mode::Creative,
                    Mode::Creative => Mode::Survival,
                };
                self.session.set_mode(next);
            }
            Action::ToggleWeather => {
                let next = self.environment.weather.next();
                self.environment.set_weather(next, self.seed);
            }
            Action::SkipTime => {
                self.environment.skip_time();
            }
            Action::SaveAndQuit => self.leave_world(),
            Action::Respawn => {
                self.session.respawn(self.spawn);
                self.placed = false;
                self.set_screen(Screen::Playing);
            }
            Action::Adjust(setting, step) => self.adjust(setting, step),
            Action::Slot(index) => self.click_slot(index),
            Action::Take(block) => {
                let inventory = &mut self.session.inventory;
                inventory.slots[inventory.selected] = Some(Stack { block, count: 1 });
            }
        }
    }

    pub(super) fn click_slot(&mut self, index: usize) {
        let inventory = &mut self.session.inventory;
        match self.session.mode {
            // The creative screen only shows the hotbar row.
            Mode::Creative => inventory.selected = index % HOTBAR,
            Mode::Survival => match self.held_slot.take() {
                Some(from) => inventory.slots.swap(from, index),
                None if inventory.slots[index].is_some() => self.held_slot = Some(index),
                None => {}
            },
        }
    }

    /// Creative "pick block": hold whatever is being looked at.
    pub(super) fn pick_block(&mut self) {
        if self.session.mode != Mode::Creative {
            return;
        }
        if let Some(hit) = self.session.target(&self.world) {
            let block = self.world.block(hit.block);
            let inventory = &mut self.session.inventory;
            let existing = inventory.slots[..HOTBAR].iter().position(|s| s.is_some_and(|s| s.block == block));
            match existing {
                Some(slot) => inventory.selected = slot,
                None => inventory.slots[inventory.selected] = Some(Stack { block, count: 1 }),
            }
        }
    }

    /// Keys on the "new world" screen are text entry.
    pub(super) fn type_key(&mut self, event: &KeyEvent, event_loop: &ActiveEventLoop) {
        if !event.state.is_pressed() {
            return;
        }
        match event.physical_key {
            PhysicalKey::Code(KeyCode::Escape) => self.back(),
            PhysicalKey::Code(KeyCode::Enter) if !event.repeat => self.act(Action::Create, event_loop),
            PhysicalKey::Code(KeyCode::Backspace) => self.form.backspace(),
            PhysicalKey::Code(KeyCode::Tab) => {
                self.form.focus = if self.form.focus == Field::Name { Field::Seed } else { Field::Name };
            }
            _ => {
                if let Some(text) = &event.text {
                    self.form.type_text(text);
                }
            }
        }
    }

    pub(super) fn key(&mut self, code: KeyCode, pressed: bool, repeat: bool) {
        let first = pressed && !repeat;
        if first {
            match code {
                KeyCode::F11 => {
                    if let Some(g) = &self.graphics {
                        let next = g.window.fullscreen().is_none().then_some(Fullscreen::Borderless(None));
                        g.window.set_fullscreen(next);
                    }
                }
                KeyCode::F3 => self.perspective = self.perspective.next(),
                KeyCode::Escape => self.back(),
                KeyCode::KeyI => match self.screen {
                    Screen::Playing => self.set_screen(Screen::Inventory),
                    Screen::Inventory => self.set_screen(Screen::Playing),
                    _ => {}
                },
                _ => {}
            }
            if let Some(slot) = HOTBAR_KEYS.iter().position(|&k| k == code)
                && matches!(self.screen, Screen::Playing | Screen::Inventory)
            {
                self.session.inventory.selected = slot;
            }
        }
        if self.screen != Screen::Playing {
            return;
        }
        match code {
            KeyCode::KeyW => self.input.forward = pressed,
            KeyCode::KeyS => self.input.back = pressed,
            KeyCode::KeyA => self.input.left = pressed,
            KeyCode::KeyD => self.input.right = pressed,
            KeyCode::Space => {
                self.input.jump = pressed;
                if first {
                    let now = Instant::now();
                    let double = self.last_space.is_some_and(|t| (now - t).as_secs_f32() < DOUBLE_TAP);
                    if double {
                        self.session.toggle_flight();
                    }
                    self.last_space = (!double).then_some(now);
                }
            }
            KeyCode::ShiftLeft => self.input.descend = pressed,
            KeyCode::ControlLeft => self.input.sprint = pressed,
            KeyCode::KeyF if first => self.session.toggle_flight(),
            KeyCode::KeyL if first => self.headlamp = !self.headlamp,
            _ => {}
        }
    }

    pub(super) fn mouse_button(&mut self, button: MouseButton, pressed: bool, event_loop: &ActiveEventLoop) {
        if self.screen != Screen::Playing {
            if pressed && button == MouseButton::Left {
                let action = self.frame.as_ref().and_then(|f| f.action_at(self.mouse));
                if let Some(action) = action {
                    self.act(action, event_loop);
                }
            }
            return;
        }
        if pressed && !self.captured {
            self.set_captured(true);
            return;
        }
        match button {
            MouseButton::Left => self.buttons.attack = pressed,
            MouseButton::Right => self.buttons.place = pressed,
            MouseButton::Middle if pressed => self.pick_block(),
            _ => {}
        }
    }
}
