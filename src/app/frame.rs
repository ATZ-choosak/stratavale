//! Advancing the game and drawing each frame.

use super::*;

/// Seconds in one step of the game, the same on every machine.
const TICK: f32 = 1.0 / 60.0;

impl App {
    /// Takes as many whole steps as the time that has passed calls for.
    pub(super) fn advance(&mut self, dt: f32) {
        self.owed += dt;
        while self.owed >= TICK {
            self.owed -= TICK;
            self.previous = self.session.player.position;
            self.simulate(TICK);
            if self.is_guest() {
                continue;
            }
            if self.is_live() || matches!(self.screen, Screen::Playing | Screen::Crafting) {
                self.session.work(TICK, &self.world);
            }
            self.session.guests_work(TICK, &self.world);
        }
        if std::mem::take(&mut self.session.open_hold) && self.screen == Screen::Playing {
            self.set_screen(Screen::Cargo);
        }
        if std::mem::take(&mut self.session.open_trade) && self.screen == Screen::Playing {
            self.set_screen(Screen::Trade);
        }
        if std::mem::take(&mut self.session.open_colony) && self.screen == Screen::Playing {
            self.set_screen(Screen::Colony);
        }
        if std::mem::take(&mut self.session.open_station) && self.screen == Screen::Playing {
            self.open_crafting();
        }
    }

    pub(super) fn open_crafting(&mut self) {
        self.session.survey(&self.world);
        self.set_screen(Screen::Crafting);
    }

    /// One step of the game.
    pub(super) fn simulate(&mut self, dt: f32) {
        let playing = self.screen == Screen::Playing;
        if !(playing || self.is_live()) || !self.world.is_loaded(self.session.player.position) {
            return;
        }
        if matches!(&self.net, lan::Net::Guest(guest) if !guest.ready) {
            return;
        }
        if !self.placed {
            let world = &self.world;
            let mut position = self.session.player.position;
            while Player::collides(position, &|p| world.block(p)) {
                position.y += 1.0;
            }
            self.session.player.teleport(position);
            self.placed = true;
        }
        // The world of several goes on while one of them is in a menu.
        let (input, buttons) = if playing { (self.input, self.buttons) } else { Default::default() };
        self.session.headlamp = self.headlamp;
        if !self.is_guest() {
            self.environment.update(dt, self.settings.day_cycle, self.seed);
        }
        let daylight = self.environment.sky().daylight;
        self.session.air =
            Air { daylight, weather: self.environment.weather, rain: self.environment.rain, day: self.environment.day };
        if let lan::Net::Guest(guest) = &mut self.net {
            guest.step(&mut self.session);
            guest.report(self.session.follow(input, buttons, dt, &self.world));
        } else {
            self.session.update(input, buttons, dt, &mut self.world);
        }
        if std::mem::take(&mut self.session.slept) {
            // Just after sunrise the next day.
            self.environment.time = 0.03;
            self.environment.day = self.environment.day.wrapping_add(1);
            self.environment.settle();
        }
        if let lan::Net::Host(host) = &mut self.net {
            let blocks = self.world.journal.replace(Vec::new()).unwrap_or_default();
            host.tell(&mut self.session, &self.environment, &blocks);
        }
        for (cell, block) in self.session.broken.drain(..) {
            self.debris.burst(cell, block);
        }
        for splash in self.session.splashes.drain(..) {
            self.debris.wake.add(splash);
        }
        for (at, along) in self.session.smoke.drain(..) {
            self.debris.smoke(at, along);
        }
        for (kind, at) in self.session.mobs.died.drain(..) {
            self.debris.burst_color(at.floor().as_ivec3(), kind.color());
        }
        let world = &self.world;
        self.debris.update(dt, &|p| world.block(p));

        self.since_save += dt;
        if self.since_save >= AUTOSAVE_SECONDS {
            self.save();
        }
        let dead = self.session.mode == Mode::Survival && self.session.vitals.dead();
        if dead && self.screen != Screen::Dead {
            self.set_screen(Screen::Dead);
        } else if !dead && self.screen == Screen::Dead && self.is_guest() {
            self.set_screen(Screen::Playing);
        }
    }

    /// Eases the lens flare and the snow of cold country toward what the
    /// player's surroundings call for.
    fn weather_effects(&mut self, dt: f32) {
        let eye = self.session.player.eye();
        let sun = self.environment.sky().sun_direction;
        let shown = scene::sun_on_lens(&self.world, eye, sun) * (1.0 - self.environment.rain);
        self.flare += (shown - self.flare) * (dt * 7.0).min(1.0);
        let snowy = scene::snowy(&self.world, eye.x.floor() as i32, eye.z.floor() as i32) as u32 as f32;
        self.flurry += (snowy - self.flurry) * (dt / 2.0).min(1.0);
    }

    pub(super) fn redraw(&mut self) {
        let now = Instant::now();
        // Clamp so a stall (e.g. dragging the window) is not one giant step.
        let dt = (now - self.last_frame).as_secs_f32().min(0.05);
        self.last_frame = now;
        let time = (now - self.started).as_secs_f32();

        // Without a world in play, the camera circles above the spawn point.
        let settings_from_title = self.screen == Screen::Settings && self.settings_return == Screen::Title;
        let in_menu = matches!(self.screen, Screen::Title | Screen::Worlds | Screen::Create | Screen::Join);
        self.attend();
        let menu = !self.in_world() && (in_menu || settings_from_title);
        let focus = if menu { self.spawn } else { self.session.player.position };
        let events = self.world.update(focus);
        if let Some(graphics) = &mut self.graphics {
            for event in events {
                match event {
                    MeshEvent::Upload(pos, mesh) => graphics.renderer.set_chunk(pos, &mesh),
                    MeshEvent::Remove(pos) => graphics.renderer.remove_chunk(pos),
                }
            }
        }
        self.advance(dt);
        self.listen(dt);
        self.weather_effects(dt);

        let camera = menu.then(|| {
            let (yaw, pitch) = (time * 0.05, -0.3_f32);
            let direction = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
            (focus + Vec3::new(0.0, 16.0, 0.0), direction)
        });
        // Draw the player part way between the last two steps, so motion stays
        // smooth whatever the screen's refresh rate. Jumps are not blended.
        let stepped = self.session.player.position;
        if self.screen == Screen::Playing && stepped.distance_squared(self.previous) < 1.0 {
            self.session.player.position = self.previous.lerp(stepped, self.owed / TICK);
        }
        // Vehicles too, or they shudder under a smoothly moving rider.
        let playing_now = self.screen == Screen::Playing;
        let t = if playing_now { (self.owed / TICK).clamp(0.0, 1.0) } else { 1.0 };
        let shown: Vec<_> = self.session.vehicles.iter().map(|v| v.between(t)).collect();
        let true_vehicles = std::mem::replace(&mut self.session.vehicles, shown);
        let true_yaw = self.session.player.yaw;
        self.session.player.yaw -= self.session.ride_turn * (1.0 - t);
        let scene = scene::compose(scene::Inputs {
            world: &self.world,
            session: &self.session,
            environment: &self.environment,
            debris: &self.debris,
            settings: &self.settings,
            time,
            headlamp: self.headlamp,
            perspective: self.perspective,
            flare: if menu { 0.0 } else { self.flare },
            flurry: self.flurry,
            camera,
        });
        self.session.player.position = stepped;
        self.session.vehicles = true_vehicles;
        self.session.player.yaw = true_yaw;

        let Some(graphics) = &mut self.graphics else { return };
        let aspect = graphics.config.width as f32 / graphics.config.height.max(1) as f32;
        self.lan.labels = if self.screen == Screen::Playing {
            scene::labels(&self.world, &self.session, &scene.view, aspect)
        } else {
            Vec::new()
        };
        let worlds: Vec<(String, Mode)> = self.worlds.iter().map(|(_, m)| mode_of(m)).collect();
        let state = UiState {
            screen: self.screen,
            session: &self.session,
            settings: &self.settings,
            worlds: &worlds,
            page: self.page,
            armed: self.armed,
            form: &self.form,
            lan: &self.lan,
            mouse: if self.captured { (-1.0, -1.0) } else { self.mouse },
            dragging: self.dragging,
            rebinding: self.rebinding,
            time,
            weather: self.environment.weather,
            time_name: self.environment.phase_name(),
            hurt: self.session.hurt_level(),
            crosshair: self.perspective != scene::Perspective::Front,
            message: &self.message,
            craft: self.craft,
            item_tab: self.item_tab,
            missing_pick: self.session.missing_pick(&self.world),
        };
        let interface = ui::draw(&state, graphics.config.width, graphics.config.height);
        let playing = self.screen == Screen::Playing;

        use wgpu::CurrentSurfaceTexture as Acquired;
        let (surface_frame, stale) = match graphics.surface.get_current_texture() {
            Acquired::Success(frame) => (frame, false),
            Acquired::Suboptimal(frame) => (frame, true),
            Acquired::Outdated | Acquired::Lost => {
                graphics.configure();
                return;
            }
            Acquired::Timeout | Acquired::Occluded => {
                std::thread::sleep(std::time::Duration::from_millis(10));
                return;
            }
            Acquired::Validation => return,
        };
        let target = surface_frame.texture.create_view(&Default::default());
        graphics.renderer.set_shadow_quality(self.settings.shadows);
        graphics.renderer.render(
            &target,
            &renderer::Frame {
                view: scene.view,
                sky: scene.sky,
                outline: scene.outline.filter(|_| playing),
                fx: &scene.fx,
                entities: &scene.entities,
                hand: &scene.hand,
                ui: &interface.vertices,
                waves: self.session.ripples.active.then_some(&self.session.ripples),
            },
        );
        graphics.window.pre_present_notify();
        graphics.renderer.queue.present(surface_frame);
        if stale {
            graphics.configure();
        }
        self.frame = Some(interface);

        self.frames += 1;
        let elapsed = (now - self.last_title).as_secs_f32();
        if elapsed >= 0.25 {
            let p = self.session.player.position;
            let fps = self.frames as f32 / elapsed;
            let title = if self.current.is_some() || matches!(self.net, lan::Net::Guest(_)) {
                let column = self.world.column(p.x.floor() as i32, p.z.floor() as i32);
                format!(
                    "Stratavale | {fps:.0} fps | x {:.0} y {:.0} z {:.0} | {} | {} | {}",
                    p.x,
                    p.y,
                    p.z,
                    column.biome.name(),
                    self.session.mode.name(),
                    self.environment.phase_name(),
                )
            } else {
                format!("Stratavale | {fps:.0} fps")
            };
            graphics.window.set_title(&title);
            self.frames = 0;
            self.last_title = now;
        }
    }
}
