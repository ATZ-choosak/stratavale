//! The side that runs the world.

use std::collections::HashMap;
use std::io;
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::time::{Duration, Instant};

use glam::{IVec3, Vec3};

use super::link::Link;
use super::message::{Ask, Hello, Offer, Query, Tell, Update, VERSION, Welcome};
use super::view::describe;
use super::wire::{decode, encode};
use super::{PATIENCE, PLAYERS, PORT, is_near, tidy_name};
use crate::game::command::{Command, PlayerId};
use crate::game::sky::Environment;
use crate::game::{Body, Session};
use crate::world::block::Block;

/// A guest never has much to say at once.
const LONGEST: usize = 4096;
/// Steps of the game between two updates.
const EVERY: u32 = 2;
/// How far off what happens is told about.
const NEAR: f32 = 80.0;

/// What a newcomer has to know of the world.
pub struct World<'a> {
    pub name: &'a str,
    pub seed: u64,
    pub terrain: u32,
    pub edits: Vec<(IVec3, Block)>,
}

struct Seat {
    id: PlayerId,
    link: Link,
    /// Each part of the picture as last sent.
    sent: HashMap<u8, Vec<u8>>,
    news: Update,
    heard: Instant,
    gone: bool,
}

pub struct Host {
    listener: TcpListener,
    /// Answers those looking for a game; without it they have to type the
    /// address.
    questions: Option<UdpSocket>,
    port: u16,
    world: String,
    /// Connected but not yet let in.
    waiting: Vec<(Link, Instant)>,
    seats: Vec<Seat>,
    steps: u32,
}

impl Host {
    /// Opens the world to others, on the usual port or one close to it.
    pub fn open(world: &str) -> io::Result<Self> {
        let mut last = io::Error::other("no free port");
        for port in PORT..PORT + 10 {
            match Self::open_at(world, SocketAddr::from(([0, 0, 0, 0], port))) {
                Ok(mut host) => {
                    host.answer_at(SocketAddr::from(([0, 0, 0, 0], PORT)));
                    return Ok(host);
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    pub fn open_at(world: &str, at: SocketAddr) -> io::Result<Self> {
        let listener = TcpListener::bind(at)?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        Ok(Self {
            listener,
            questions: None,
            port,
            world: world.into(),
            waiting: Vec::new(),
            seats: Vec::new(),
            steps: 0,
        })
    }

    /// Answers those looking for games at this address. False if it is taken.
    pub fn answer_at(&mut self, at: SocketAddr) -> bool {
        self.questions = UdpSocket::bind(at).ok().filter(|s| s.set_nonblocking(true).is_ok());
        self.questions.is_some()
    }

    #[cfg(test)]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Where to be found, for telling the others.
    pub fn address(&self) -> String {
        // Nothing is sent: this only asks which way the network lies.
        let own = UdpSocket::bind("0.0.0.0:0").and_then(|s| {
            s.connect(("10.255.255.255", 1))?;
            s.local_addr()
        });
        let ip = own.map_or_else(|_| "?".to_string(), |a| a.ip().to_string());
        if self.port == PORT { ip } else { format!("{ip}:{}", self.port) }
    }

    fn answer_questions(&self) {
        let Some(socket) = &self.questions else { return };
        let mut buffer = [0; 64];
        for _ in 0..16 {
            let (length, from) = match socket.recv_from(&mut buffer) {
                Ok(got) => got,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return,
                Err(_) => continue,
            };
            let SocketAddr::V4(at) = from else { continue };
            if !is_near(*at.ip()) || !decode::<Query>(&buffer[..length]).is_some_and(|q| q.is_ours()) {
                continue;
            }
            let players = self.seats.len() as u8 + 1;
            let offer = Offer { query: Query::new(), port: self.port, world: self.world.clone(), players };
            let _ = socket.send_to(&encode(&offer), from);
        }
    }

    /// Takes calls. Returns those who want in and may come, by name.
    pub fn callers(&mut self) -> Vec<(Link, String)> {
        self.answer_questions();
        while let Ok((stream, from)) = self.listener.accept() {
            let near = matches!(from, SocketAddr::V4(at) if is_near(*at.ip()));
            if near
                && self.waiting.len() < 8
                && let Ok(link) = Link::new(stream, LONGEST)
            {
                self.waiting.push((link, Instant::now()));
            }
        }
        let mut callers = Vec::new();
        for (link, since) in std::mem::take(&mut self.waiting) {
            match link.receive() {
                Ok(Some(message)) => {
                    let Some(hello) = decode::<Hello>(&message).filter(Hello::is_ours) else {
                        link.close();
                        continue;
                    };
                    let refused = if hello.version != VERSION {
                        Some("That game is a different version")
                    } else if self.seats.len() + callers.len() + 1 >= PLAYERS {
                        Some("That game is full")
                    } else {
                        None
                    };
                    match refused {
                        Some(why) => {
                            link.send(encode(&Tell::Refused(why.into())));
                        }
                        None => callers.push((link, tidy_name(&hello.name))),
                    }
                }
                Ok(None) if since.elapsed() < Duration::from_secs(5) => self.waiting.push((link, since)),
                _ => link.close(),
            }
        }
        callers
    }

    /// Lets someone in with the body they had, or a new one.
    pub fn admit(&mut self, link: Link, name: &str, body: Body, session: &mut Session, world: World) {
        let free = (1..).map(PlayerId).find(|id| self.seats.iter().all(|s| s.id != *id));
        let Some(id) = free else { return };
        let welcome = Welcome {
            id: id.0,
            name: name.to_string(),
            world: world.name.to_string(),
            seed: world.seed,
            terrain: world.terrain,
            mode: session.mode,
            position: body.player.position,
            yaw: body.player.yaw,
            pitch: body.player.pitch,
            selected: body.inventory.selected,
            edits: world.edits,
        };
        if link.send(encode(&Tell::Welcome(Box::new(welcome)))) {
            session.welcome(body, id, name);
            let news = Update::default();
            self.seats.push(Seat { id, link, sent: HashMap::new(), news, heard: Instant::now(), gone: false });
        }
    }

    /// Does what the guests ask. Returns those who have left.
    pub fn hear(&mut self, session: &mut Session, terrain: &crate::world::World, spawn: Vec3) -> Vec<PlayerId> {
        for seat in &mut self.seats {
            // Not more at once than an honest guest has to say.
            for _ in 0..240 {
                let message = match seat.link.receive() {
                    Ok(Some(message)) => message,
                    Ok(None) => break,
                    Err(()) => {
                        seat.gone = true;
                        break;
                    }
                };
                seat.heard = Instant::now();
                match decode::<Ask>(&message) {
                    Some(Ask::Step(report)) => session.hear(seat.id, report),
                    Some(Ask::Do(action)) => session.obey(Command { player: seat.id, action }, terrain),
                    Some(Ask::Respawn) => session.revive(seat.id, spawn),
                    Some(Ask::Still) => {}
                    None => seat.gone = true,
                }
            }
            seat.gone |= seat.heard.elapsed() > Duration::from_secs(PATIENCE);
        }
        let (gone, seats) = std::mem::take(&mut self.seats).into_iter().partition(|s: &Seat| s.gone);
        self.seats = seats;
        gone.into_iter()
            .map(|seat| {
                seat.link.close();
                seat.id
            })
            .collect()
    }

    /// Notes what one step of the game brought and passes it on. To be called
    /// before what happened is cleared away.
    pub fn tell(&mut self, session: &mut Session, environment: &Environment, blocks: &[(IVec3, Block)]) {
        for seat in &mut self.seats {
            let Some(body) = session.guests.iter_mut().find(|g| g.id == seat.id) else { continue };
            let eye = body.player.position;
            let near = |at: Vec3| at.distance(eye) < NEAR;
            let events = &mut seat.news.events;
            events.cues.extend(body.cues.drain(..).filter(|(_, at)| at.is_none_or(near)));
            for (bit, flag) in
                [&mut body.open_station, &mut body.open_trade, &mut body.open_colony, &mut body.open_hold]
                    .into_iter()
                    .enumerate()
            {
                events.open |= u8::from(std::mem::take(flag)) << bit;
            }
            events.broken.extend(session.broken.iter().filter(|(p, _)| near(p.as_vec3())));
            events.splashes.extend(session.splashes.iter().filter(|s| near(s.at)));
            events.smoke.extend(session.smoke.iter().filter(|(p, _)| near(*p)));
            events.died.extend(session.mobs.died.iter().filter(|(_, p)| near(*p)));
            seat.news.blocks.extend(blocks);
        }
        self.steps += 1;
        if !self.steps.is_multiple_of(EVERY) {
            return;
        }
        for seat in &mut self.seats {
            let Some(slot) = session.guests.iter().position(|g| g.id == seat.id) else { continue };
            let mut update = std::mem::take(&mut seat.news);
            for (part, bytes) in session.as_player(slot + 1, |s| describe(s, environment)) {
                if seat.sent.get(&part) != Some(&bytes) {
                    seat.sent.insert(part, bytes.clone());
                    update.parts.push((part, bytes));
                }
            }
            if !seat.link.send(encode(&Tell::Update(Box::new(update)))) {
                seat.gone = true;
            }
        }
    }
}
