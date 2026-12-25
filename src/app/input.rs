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
        self.save_settings();
    }

    pub(super) fn save_settings(&mut self) {
        if let Err(e) = self.store.write_settings(&self.settings) {
            self.message = format!("Could not save settings: {e}");
        }
    }

    pub(super) fn back(&mut self) {
        match self.screen {
            Screen::Worlds => self.set_screen(Screen::Title),
            Screen::Join => {
                self.close_join();
                self.set_screen(Screen::Title);
            }
            Screen::Create => self.set_screen(Screen::Worlds),
            Screen::Settings => self.set_screen(self.settings_return),
            Screen::Controls => self.set_screen(Screen::Settings),
            Screen::Paused | Screen::Inventory | Screen::Crafting | Screen::Cargo | Screen::Trade | Screen::Colony => {
                self.set_screen(Screen::Playing)
            }
            Screen::Achievements => self.set_screen(Screen::Paused),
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
            Action::Focus(field @ (Field::Player | Field::Address)) => self.lan.focus = field,
            Action::Focus(field) => self.form.focus = field,
            Action::JoinGame => self.open_join(),
            Action::Join => {
                let address = self.lan.typed.clone();
                self.join(&address);
            }
            Action::JoinFound(i) => {
                if let Some(address) = self.lan.found.get(i).map(|f| f.address.clone()) {
                    self.join(&address);
                }
            }
            Action::OpenToLan => self.open_to_lan(),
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
                // The host does it, and the screen goes once they have.
                if let lan::Net::Guest(guest) = &mut self.net {
                    guest.respawn();
                    return;
                }
                self.session.respawn(self.session.waking(self.spawn));
                self.placed = false;
                self.set_screen(Screen::Playing);
            }
            Action::Adjust(setting, step) => self.adjust(setting, step),
            Action::Controls => self.set_screen(Screen::Controls),
            Action::Rebind(bind) => self.rebinding = Some(bind),
            Action::ResetKeys => {
                self.settings.keys = Default::default();
                self.rebinding = None;
                self.save_settings();
            }
            // Dragged, not clicked: see `grab` and `release`.
            Action::Slot(_) | Action::Take(_) => {}
            Action::OpenCrafting => self.open_crafting(),
            Action::ItemTab(tab) => self.item_tab = tab,
            Action::CraftTab(category) => {
                self.craft.category = category;
                if let Some(first) = RECIPES.iter().position(|r| r.category == category) {
                    self.craft.selected = first;
                }
            }
            Action::Recipe(index) => self.craft.selected = index,
            Action::CraftReady => self.craft.ready_only = !self.craft.ready_only,
            Action::Craft => {
                self.command(Deed::Craft(self.craft.selected));
            }
            Action::Pin => {
                let out = RECIPES.get(self.craft.selected).map(|r| r.out);
                let next = out.filter(|_| self.session.progress.pinned != out);
                self.command(Deed::Pin(next));
            }
            Action::Achievements => self.set_screen(Screen::Achievements),
            Action::Buy(index) => {
                self.command(Deed::Buy(index));
            }
            Action::SellSlot(slot) => {
                self.command(Deed::Sell(slot));
            }
            Action::Deliver(index) => {
                self.command(Deed::Deliver(index));
            }
            Action::NextSeason => self.environment.skip_season(),
            Action::Invite => {
                self.command(Deed::Invite);
                if !self.is_guest() {
                    self.session.look_over(&self.world);
                }
            }
            Action::NextJob(index) => {
                self.command(Deed::NextJob(index));
            }
        }
    }

    /// Asks the game to do something on behalf of the player at this machine.
    pub(super) fn command(&mut self, action: Deed) -> bool {
        // Flying is part of walking about, which guests do for themselves.
        if let lan::Net::Guest(guest) = &mut self.net
            && action != Deed::ToggleFlight
        {
            guest.ask(action);
            return true;
        }
        self.session.apply(Command { player: self.session.id, action })
    }

    /// The button went down on something in the inventory.
    fn grab(&mut self, action: Action) {
        let held = match action {
            Action::Slot(index) => self.session.stack(index),
            _ => None,
        };
        let inventory = &mut self.session.inventory;
        self.dragging = match action {
            Action::Take(block) => Some(Drag::New(block)),
            Action::Slot(index) => {
                // Pressing a hotbar slot also holds it.
                if self.session.mode == Mode::Creative && index < HOTBAR {
                    inventory.selected = index;
                }
                held.map(|_| Drag::Slot(index))
            }
            _ => return,
        };
    }

    /// The button came up: put down what was being dragged.
    fn release(&mut self) {
        let Some(drag) = self.dragging.take() else { return };
        let Some(frame) = &self.frame else { return };
        let target = frame.action_at(self.mouse);
        let outside = frame.panel.is_some_and(|p| !p.contains(self.mouse));
        let creative = self.session.mode == Mode::Creative;
        let deed = match (drag, target) {
            (Drag::Slot(from), Some(Action::Slot(to))) => Deed::MoveSlot(from, to),
            (Drag::New(block), Some(Action::Slot(to))) => Deed::FillSlot(to, block),
            // Out of the window: creative just clears, survival throws.
            (Drag::Slot(from), _) if outside && creative => Deed::ClearSlot(from),
            (Drag::Slot(from), _) if outside => Deed::ThrowSlot(from),
            _ => return,
        };
        self.command(deed);
        self.click();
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
                None => {
                    let slot = inventory.selected;
                    self.command(Deed::FillSlot(slot, block));
                }
            }
        }
    }

    /// Keys on the "new world" and "join" screens are text entry.
    pub(super) fn type_key(&mut self, event: &KeyEvent, event_loop: &ActiveEventLoop) {
        if !event.state.is_pressed() {
            return;
        }
        let joining = self.screen == Screen::Join;
        match event.physical_key {
            PhysicalKey::Code(KeyCode::Escape) => self.back(),
            PhysicalKey::Code(KeyCode::Enter) if joining && !event.repeat => self.act(Action::Join, event_loop),
            PhysicalKey::Code(KeyCode::Backspace) if joining => self.lan.backspace(),
            PhysicalKey::Code(KeyCode::Tab) if joining => {
                self.lan.focus = if self.lan.focus == Field::Player { Field::Address } else { Field::Player };
            }
            _ if joining => {
                if let Some(text) = &event.text {
                    self.lan.type_text(text);
                }
            }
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
        if let Some(bind) = self.rebinding {
            if first {
                if code == KeyCode::Escape {
                    self.rebinding = None;
                } else if self.settings.keys.set(bind, code) {
                    self.rebinding = None;
                    self.save_settings();
                }
            }
            return;
        }
        let bind = self.settings.keys.bound(code);
        if first {
            match code {
                KeyCode::F11 => {
                    if let Some(g) = &self.graphics {
                        let next = g.window.fullscreen().is_none().then_some(Fullscreen::Borderless(None));
                        g.window.set_fullscreen(next);
                    }
                }
                KeyCode::Escape => self.back(),
                _ => {}
            }
            match bind {
                Some(Bind::View) => self.perspective = self.perspective.next(),
                Some(Bind::Inventory) => match self.screen {
                    Screen::Playing => self.set_screen(Screen::Inventory),
                    Screen::Inventory | Screen::Crafting | Screen::Cargo | Screen::Trade | Screen::Colony => {
                        self.set_screen(Screen::Playing)
                    }
                    _ => {}
                },
                Some(Bind::Craft) => match self.screen {
                    Screen::Playing | Screen::Inventory => self.open_crafting(),
                    Screen::Crafting => self.set_screen(Screen::Playing),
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
        let Some(bind) = bind else { return };
        match bind {
            Bind::Forward => self.input.forward = pressed,
            Bind::Back => self.input.back = pressed,
            Bind::Left => self.input.left = pressed,
            Bind::Right => self.input.right = pressed,
            Bind::Jump => {
                self.input.jump = pressed;
                if first {
                    let now = Instant::now();
                    let double = self.last_space.is_some_and(|t| (now - t).as_secs_f32() < DOUBLE_TAP);
                    if double {
                        self.command(Deed::ToggleFlight);
                    }
                    self.last_space = (!double).then_some(now);
                }
            }
            Bind::Down => self.input.descend = pressed,
            Bind::Sprint => self.input.sprint = pressed,
            Bind::Fly if first => {
                self.command(Deed::ToggleFlight);
            }
            Bind::Lamp if first => self.headlamp = !self.headlamp,
            Bind::Drop if first => {
                self.command(Deed::ThrowHeld);
            }
            _ => {}
        }
    }

    pub(super) fn mouse_button(&mut self, button: MouseButton, pressed: bool, event_loop: &ActiveEventLoop) {
        if self.screen != Screen::Playing {
            if button != MouseButton::Left {
                return;
            }
            if !pressed {
                self.release();
                return;
            }
            match self.frame.as_ref().and_then(|f| f.action_at(self.mouse)) {
                Some(action @ (Action::Slot(_) | Action::Take(_))) => self.grab(action),
                Some(action) => self.act(action, event_loop),
                None => {}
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
