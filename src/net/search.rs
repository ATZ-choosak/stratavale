//! Looking for games on the local network.

use std::io;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use super::message::{Offer, Query, VERSION};
use super::wire::{decode, encode};
use super::{PORT, is_near, tidy_name};

const MOST: usize = 3;

#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub address: String,
    pub world: String,
    pub players: u8,
    /// The same version of the game, so that it can be joined.
    pub fits: bool,
}

pub struct Search {
    socket: UdpSocket,
    /// Where questions go: everywhere on the network, and this machine.
    whom: &'static [&'static str],
    asked: Option<Instant>,
    found: Vec<(Found, Instant)>,
}

impl Search {
    pub fn new() -> io::Result<Self> {
        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.set_broadcast(true)?;
        Self::with(socket, &["255.255.255.255", "127.0.0.1"])
    }

    pub fn with(socket: UdpSocket, whom: &'static [&'static str]) -> io::Result<Self> {
        socket.set_nonblocking(true)?;
        Ok(Self { socket, whom, asked: None, found: Vec::new() })
    }

    /// Asks round every second and gathers the answers.
    pub fn look(&mut self) {
        if self.asked.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.asked = Some(Instant::now());
            let question = encode(&Query::new());
            for to in self.whom {
                let _ = self.socket.send_to(&question, (*to, PORT));
            }
        }
        let mut buffer = [0; 256];
        for _ in 0..32 {
            let (length, from) = match self.socket.recv_from(&mut buffer) {
                Ok(got) => got,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                // Windows tells here of questions nobody was there to take.
                Err(_) => continue,
            };
            let SocketAddr::V4(at) = from else { continue };
            if !is_near(*at.ip()) {
                continue;
            }
            let Some(offer) = decode::<Offer>(&buffer[..length]).filter(|o| o.query.is_ours()) else { continue };
            let found = Found {
                address: format!("{}:{}", at.ip(), offer.port),
                world: tidy_name(&offer.world),
                players: offer.players,
                fits: offer.query.version == VERSION,
            };
            self.note(found);
        }
        self.found.retain(|(_, seen)| seen.elapsed() < Duration::from_secs(4));
    }

    fn note(&mut self, found: Found) {
        let port = |f: &Found| f.address.rsplit(':').next().map(str::to_string);
        // This very machine answers at two addresses; the one is enough.
        let own = |f: &Found| f.address.starts_with("127.");
        let same = self.found.iter().position(|(f, _)| {
            f.address == found.address || (own(f) || own(&found)) && port(f) == port(&found) && f.world == found.world
        });
        match same {
            Some(i) => {
                let keep = self.found[i].0.address.clone();
                self.found[i] = (Found { address: keep, ..found }, Instant::now());
            }
            None if self.found.len() < MOST => self.found.push((found, Instant::now())),
            None => {}
        }
    }

    pub fn found(&self) -> Vec<Found> {
        self.found.iter().map(|(f, _)| f.clone()).collect()
    }
}
