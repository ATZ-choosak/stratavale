//! Opening, saving, creating and leaving worlds.

use super::*;

/// Notes what belongs to the player at hand.
fn record(meta: &mut WorldMeta, session: &Session) {
    let player = &session.player;
    meta.position = Some(player.position);
    meta.yaw = player.yaw;
    meta.pitch = player.pitch;
    meta.flying = player.flying;
    meta.health = session.vitals.health;
    meta.air = session.vitals.air;
    meta.food = session.vitals.food;
    meta.coins = session.coins;
    meta.home = session.home;
    meta.heat = session.heat;
    meta.water = session.can_water;
    meta.goals = session.progress.goals;
    meta.earned = session.progress.earned;
    meta.pinned = session.progress.pinned;
    meta.selected = session.inventory.selected;
    meta.slots = session.inventory.slots.iter().enumerate().filter_map(|(i, s)| s.map(|s| (i, s))).collect();
}

/// Gives a player back what was noted of them.
pub(super) fn dress(session: &mut Session, meta: &WorldMeta, spawn: Vec3) {
    session.player.teleport(meta.position.unwrap_or(spawn));
    session.player.yaw = meta.yaw;
    session.player.pitch = meta.pitch;
    session.player.flying = meta.flying && session.mode == Mode::Creative;
    // A world never entered keeps the starting inventory of its mode.
    if meta.position.is_some() {
        session.inventory.slots = [None; SLOTS];
        for &(slot, stack) in &meta.slots {
            session.inventory.slots[slot] = Some(stack);
        }
        session.inventory.upgrade(session.mode);
        session.inventory.selected = meta.selected;
        session.vitals.health = meta.health;
        session.vitals.air = meta.air;
        session.vitals.food = meta.food;
    }
    session.home = meta.home;
    if session.vitals.dead() {
        session.respawn(session.waking(spawn));
    }
    session.coins = meta.coins;
    session.heat = meta.heat;
    session.can_water = meta.water;
    session.progress.goals = meta.goals;
    session.progress.earned = meta.earned;
    session.progress.pinned = meta.pinned;
}

impl App {
    /// Writes down what everyone visiting has.
    pub(super) fn save_guests(&mut self) {
        let Some(dir) = &self.current else { return };
        for slot in 1..=self.session.guests.len() {
            let mut meta = WorldMeta::new("", self.seed, self.session.mode);
            let name = self.session.as_player(slot, |s| {
                record(&mut meta, s);
                s.name.clone()
            });
            if let Err(e) = self.store.save_guest(dir, &name, &meta) {
                self.message = format!("Could not save {name}: {e}");
            }
        }
    }

    pub(super) fn open_world(&mut self, seed: u64, terrain: u32) {
        self.terrain = terrain;
        self.seed = seed;
        self.world = World::with_terrain(seed, self.settings.distance, terrain);
        self.spawn = spawn_point(&self.world);
        self.debris.clear();
        if let Some(graphics) = &mut self.graphics {
            graphics.renderer.clear_chunks();
        }
    }

    /// Writes the world being played to disk.
    pub(super) fn save(&mut self) {
        self.since_save = 0.0;
        let Some(dir) = &self.current else { return };
        self.session.shut_lids(&mut self.world);
        let session = &self.session;
        let mut meta = WorldMeta::new(&self.world_name, self.seed, session.mode);
        record(&mut meta, session);
        meta.time = self.environment.time;
        meta.weather = self.environment.weather;
        meta.camps = session.camps.clone();
        meta.market = session.market.clone();
        meta.colony = session.colony.clone();
        meta.day = self.environment.day;
        meta.terrain = self.terrain;
        meta.vehicles = session.vehicles.clone();
        meta.aboard = session.riding.filter(|&i| session.vehicles.get(i).is_some_and(|v| v.aloft()));
        meta.links = session.links.clone();
        meta.chests =
            session.chests.iter().filter(|(_, c)| c.iter().any(Option::is_some)).map(|(&p, &c)| (p, c)).collect();
        meta.chests.sort_by_key(|(p, _)| p.to_array());
        let edits: Vec<_> = self.world.edits().collect();
        self.message = match self.store.write(dir, &meta, &edits) {
            Ok(()) => String::new(),
            Err(e) => format!("Could not save: {e}"),
        };
        self.save_guests();
    }

    pub(super) fn load(&mut self, dir: PathBuf) {
        let (meta, edits) = match self.store.load(&dir) {
            Ok(data) => data,
            Err(e) => {
                self.message = format!("Could not load: {e}");
                return;
            }
        };
        self.open_world(meta.seed, meta.terrain);
        self.world.load_edits(&edits);

        let mut session = Session::new(meta.mode, meta.position.unwrap_or(self.spawn));
        dress(&mut session, &meta, self.spawn);
        session.vehicles = meta.vehicles;
        session.riding = meta.aboard.filter(|&i| i < session.vehicles.len());
        // Saved in the air, so still in the air.
        if let Some(balloon) = session.riding.and_then(|i| session.vehicles.get_mut(i)) {
            balloon.burner = Some(0.0);
        }
        session.links = meta.links;
        session.camps = meta.camps;
        session.market = meta.market;
        session.colony = meta.colony;
        session.chests = meta.chests.into_iter().collect();
        self.previous = session.player.position;
        self.owed = 0.0;
        session.farm.restore(&edits);
        session.fluids.restore(edits);

        self.session = session;
        self.environment = Environment::new(meta.time, meta.weather);
        self.environment.day = meta.day;
        self.environment.settle();
        self.flurry = 0.0;
        self.current = Some(dir);
        self.world_name = meta.name;
        self.message.clear();
        self.placed = false;
        self.since_save = 0.0;
        self.set_screen(Screen::Playing);
    }

    pub(super) fn create_world(&mut self) {
        let typed = self.form.name.trim();
        let name = if typed.is_empty() { format!("World {}", self.worlds.len() + 1) } else { typed.to_string() };
        let meta = WorldMeta::new(&name, save::seed_from_text(&self.form.seed), self.form.mode);
        match self.store.create(&meta) {
            Ok(dir) => self.load(dir),
            Err(e) => self.message = format!("Could not create: {e}"),
        }
    }

    pub(super) fn leave_world(&mut self) {
        if self.is_guest() {
            self.leave_as_guest();
            return;
        }
        // Leaving from the death screen: come back alive.
        if self.session.vitals.dead() {
            self.session.respawn(self.session.waking(self.spawn));
        }
        self.save();
        // Keep the message if the save failed, and stay loaded to try again.
        if self.message.is_empty() {
            self.hang_up();
            self.current = None;
            self.worlds = self.store.list();
            self.set_screen(Screen::Title);
        }
    }
}
