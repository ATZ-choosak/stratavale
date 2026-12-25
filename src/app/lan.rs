//! Playing with others: opening a world to them, and joining one of theirs.

use super::*;
use crate::game::command::PlayerId;
use crate::game::{Body, HOTBAR};
use crate::net::{Calling, Guest, Host, Hosted, Search, Welcome, tidy_name};

/// Who else is in the world being played.
#[derive(Default)]
pub(super) enum Net {
    #[default]
    Alone,
    /// Others may come into this world.
    Host(Box<Host>),
    /// This is someone else's world.
    Guest(Box<Guest>),
}

impl App {
    pub(super) fn is_guest(&self) -> bool {
        matches!(self.net, Net::Guest(_))
    }

    /// Whether the world goes on whatever screen is open here.
    pub(super) fn is_live(&self) -> bool {
        !matches!(self.net, Net::Alone)
    }

    pub(super) fn in_world(&self) -> bool {
        self.current.is_some() || self.is_guest()
    }

    pub(super) fn open_join(&mut self) {
        self.lan.name = self.settings.player.clone();
        self.lan.found.clear();
        // Without it an address can still be typed.
        self.search = Search::new().ok();
        self.set_screen(Screen::Join);
    }

    pub(super) fn close_join(&mut self) {
        self.search = None;
        self.calling = None;
        self.lan.calling = false;
        self.keep_name();
    }

    fn keep_name(&mut self) {
        let name = tidy_name(&self.lan.name);
        if name != self.settings.player {
            self.settings.player = name;
            self.save_settings();
        }
    }

    pub(super) fn join(&mut self, address: &str) {
        if self.calling.is_some() {
            return;
        }
        self.message.clear();
        self.keep_name();
        match Calling::new(address, &self.settings.player) {
            Ok(calling) => {
                self.calling = Some(calling);
                self.lan.calling = true;
            }
            Err(e) => self.message = e,
        }
    }

    pub(super) fn open_to_lan(&mut self) {
        if self.is_live() || self.current.is_none() {
            return;
        }
        match Host::open(&self.world_name) {
            Ok(host) => self.host_with(host),
            Err(e) => self.message = format!("Could not open to LAN: {e}"),
        }
    }

    pub(super) fn host_with(&mut self, host: Host) {
        self.lan.address = Some(host.address());
        self.net = Net::Host(Box::new(host));
        self.session.name = self.settings.player.clone();
        self.world.journal = Some(Vec::new());
        self.message.clear();
    }

    /// Stops playing together, whichever side this is.
    pub(super) fn hang_up(&mut self) {
        self.net = Net::Alone;
        self.session.guests.clear();
        self.session.peers.clear();
        self.world.others.clear();
        self.world.journal = None;
        self.lan.address = None;
    }

    /// Deals with whatever has come over the network. Done every frame.
    pub(super) fn attend(&mut self) {
        if let Some(search) = &mut self.search {
            search.look();
            self.lan.found = search.found();
        }
        if let Some(answer) = self.calling.as_ref().and_then(|c| c.answer()) {
            self.calling = None;
            self.lan.calling = false;
            match answer {
                Ok((link, welcome)) => self.enter(Guest::new(link), welcome),
                Err(e) => self.message = e,
            }
        }
        match std::mem::take(&mut self.net) {
            Net::Alone => {}
            Net::Host(mut host) => {
                self.receive_guests(&mut host);
                self.net = Net::Host(host);
            }
            Net::Guest(mut guest) => {
                let jumps = self.session.jumps;
                match guest.listen(&mut self.session, &mut self.environment, &mut self.world) {
                    Ok(events) => {
                        self.net = Net::Guest(guest);
                        // Put somewhere new, so make sure it is not in a wall.
                        self.placed &= jumps == self.session.jumps;
                        let s = &mut self.session;
                        s.broken.extend(events.broken);
                        s.cues.extend(events.cues);
                        s.splashes.extend(events.splashes);
                        s.smoke.extend(events.smoke);
                        s.mobs.died.extend(events.died);
                        s.open_station |= events.open & 1 != 0;
                        s.open_trade |= events.open & 2 != 0;
                        s.open_colony |= events.open & 4 != 0;
                        s.open_hold |= events.open & 8 != 0;
                    }
                    Err(why) => {
                        self.leave_as_guest();
                        self.message = why;
                    }
                }
            }
        }
        self.lan.guest = self.is_guest();
        self.lan.players = match self.is_live() {
            true => {
                let mut names = vec![self.session.name.clone()];
                names.extend(self.session.others().into_iter().map(|p| p.name));
                names
            }
            false => Vec::new(),
        };
    }

    fn receive_guests(&mut self, host: &mut Host) {
        for (link, name) in host.callers() {
            // Each name belongs to one player at a time.
            let taken = |n: &str| {
                let same = |other: &str| other.eq_ignore_ascii_case(n);
                same(&self.session.name) || self.session.guests.iter().any(|g| same(&g.name))
            };
            let name = match (2..).map(|n| format!("{name} {n}")).find(|n| !taken(n)) {
                Some(other) if taken(&name) => other,
                _ => name,
            };
            let mut fresh = Session::new(self.session.mode, self.spawn);
            if let Some(meta) = self.current.as_ref().and_then(|dir| self.store.load_guest(dir, &name)) {
                worlds::dress(&mut fresh, &meta, self.spawn);
            }
            let world = Hosted {
                name: &self.world_name,
                seed: self.seed,
                terrain: self.terrain,
                edits: self.world.edits().collect(),
            };
            host.admit(link, &name, Body::from(fresh), &mut self.session, world);
            self.session.announce(format!("{name} has joined"));
        }
        for id in host.hear(&mut self.session, &self.world, self.spawn) {
            self.see_off(id);
        }
        self.world.others = self.session.guests.iter().map(|g| g.player.position).collect();
    }

    /// Someone has left: keep what they have for the next time.
    fn see_off(&mut self, id: PlayerId) {
        self.save_guests();
        if let Some(body) = self.session.part_with(id, &self.world) {
            self.session.announce(format!("{} has left", body.name));
        }
    }

    /// Goes into the world that let this player in.
    fn enter(&mut self, guest: Guest, welcome: Welcome) {
        self.search = None;
        self.open_world(welcome.seed, welcome.terrain);
        self.world.load_edits(&welcome.edits);
        let mut session = Session::new(welcome.mode, welcome.position);
        session.id = PlayerId(welcome.id);
        session.name = tidy_name(&welcome.name);
        session.player.yaw = welcome.yaw;
        session.player.pitch = welcome.pitch.clamp(-1.5, 1.5);
        session.inventory.selected = welcome.selected.min(HOTBAR - 1);
        self.previous = session.player.position;
        self.session = session;
        self.environment = Environment::new(0.1, Weather::Clear);
        self.flurry = 0.0;
        self.owed = 0.0;
        self.world_name = tidy_name(&welcome.world);
        self.current = None;
        self.placed = false;
        self.message.clear();
        self.net = Net::Guest(Box::new(guest));
        self.set_screen(Screen::Playing);
    }

    /// Back to the title screen; the host keeps what this player had.
    pub(super) fn leave_as_guest(&mut self) {
        self.hang_up();
        self.session = Session::new(Mode::Creative, self.spawn);
        self.worlds = self.store.list();
        self.message.clear();
        self.set_screen(Screen::Title);
    }
}
