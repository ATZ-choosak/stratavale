//! Advancing the game and drawing each frame.

use super::*;

impl App {
    /// Advances the game by one frame.
    pub(super) fn simulate(&mut self, dt: f32) {
        if self.screen != Screen::Playing || !self.world.is_loaded(self.session.player.position) {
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
        self.environment.update(dt, self.settings.day_cycle, self.seed);
        self.session.update(self.input, self.buttons, dt, &mut self.world);
        for (cell, block) in self.session.broken.drain(..) {
            self.debris.burst(cell, block);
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
        if self.session.mode == Mode::Survival && self.session.vitals.dead() {
            self.set_screen(Screen::Dead);
        }
    }

    pub(super) fn redraw(&mut self) {
        let now = Instant::now();
        // Clamp so a stall (e.g. dragging the window) is not one giant step.
        let dt = (now - self.last_frame).as_secs_f32().min(0.05);
        self.last_frame = now;
        let time = (now - self.started).as_secs_f32();

        // Without a world in play, the camera circles above the spawn point.
        let settings_from_title = self.screen == Screen::Settings && self.settings_return == Screen::Title;
        let menu = self.current.is_none()
            && (matches!(self.screen, Screen::Title | Screen::Worlds | Screen::Create) || settings_from_title);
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
        self.simulate(dt);
        self.listen();

        let camera = menu.then(|| {
            let (yaw, pitch) = (time * 0.05, -0.3_f32);
            let direction = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), yaw.sin() * pitch.cos());
            (focus + Vec3::new(0.0, 16.0, 0.0), direction)
        });
        let scene = scene::compose(scene::Inputs {
            world: &self.world,
            session: &self.session,
            environment: &self.environment,
            debris: &self.debris,
            settings: &self.settings,
            time,
            headlamp: self.headlamp,
            perspective: self.perspective,
            camera,
        });

        let Some(graphics) = &mut self.graphics else { return };
        let worlds: Vec<(String, Mode)> = self.worlds.iter().map(|(_, m)| mode_of(m)).collect();
        let state = UiState {
            screen: self.screen,
            session: &self.session,
            settings: &self.settings,
            worlds: &worlds,
            page: self.page,
            armed: self.armed,
            form: &self.form,
            mouse: if self.captured { (-1.0, -1.0) } else { self.mouse },
            held_slot: self.held_slot,
            weather: self.environment.weather,
            time_name: self.environment.phase_name(),
            hurt: self.session.hurt_level(),
            crosshair: self.perspective != scene::Perspective::Front,
            message: &self.message,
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
            let title = if self.current.is_some() {
                let column = self.world.generator.column(p.x.floor() as i32, p.z.floor() as i32);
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
