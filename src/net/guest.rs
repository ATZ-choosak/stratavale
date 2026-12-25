//! The side that plays in someone else's world.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use super::link::Link;
use super::message::{Ask, Events, Hello, Tell, Welcome};
use super::view::Picture;
use super::wire::{decode, encode};
use super::{PATIENCE, PORT, is_near};
use crate::game::command::Action;
use crate::game::sky::Environment;
use crate::game::{Report, Session};
use crate::world::World;

/// Everything built in a large world has to fit in one message.
const LONGEST: usize = 256 << 20;
/// Of the way to where things are told to be, how far they get in one step.
/// Slower than the news comes, so that a late one does not show as a jerk.
const GLIDE: f32 = 0.4;

/// A call that has not been answered yet.
pub struct Calling {
    answer: Receiver<Result<(Link, Welcome), String>>,
}

/// The machine meant by what was typed: an address, maybe with a port.
fn parse(address: &str) -> Option<SocketAddrV4> {
    let address = address.trim();
    let at = address.parse().ok().or_else(|| Some(SocketAddrV4::new(address.parse::<Ipv4Addr>().ok()?, PORT)))?;
    is_near(*at.ip()).then_some(at)
}

fn call(at: SocketAddrV4, name: &str) -> Result<(Link, Welcome), String> {
    let stream = TcpStream::connect_timeout(&SocketAddr::V4(at), Duration::from_secs(5))
        .map_err(|_| "Nobody answers at that address")?;
    let link = Link::new(stream, LONGEST).map_err(|e| e.to_string())?;
    link.send(encode(&Hello::new(name)));
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(30) {
        match link.receive() {
            Ok(Some(message)) => {
                return match decode(&message) {
                    Some(Tell::Welcome(welcome)) => Ok((link, *welcome)),
                    Some(Tell::Refused(why)) => Err(why),
                    _ => Err("That is not a game of the same version".into()),
                };
            }
            Ok(None) => thread::sleep(Duration::from_millis(5)),
            Err(()) => return Err("They hung up".into()),
        }
    }
    Err("No answer".into())
}

impl Calling {
    pub fn new(address: &str, name: &str) -> Result<Self, String> {
        let at = parse(address).ok_or("Type an address on your own network, like 192.168.1.5")?;
        let (tell, answer) = channel();
        let name = name.to_string();
        thread::spawn(move || {
            let _ = tell.send(call(at, &name));
        });
        Ok(Self { answer })
    }

    /// The answer, once there is one.
    pub fn answer(&self) -> Option<Result<(Link, Welcome), String>> {
        match self.answer.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("The call failed".into())),
        }
    }
}

pub struct Guest {
    link: Link,
    picture: Picture,
    /// How far the glide to the latest news has come.
    glide: f32,
    heard: Instant,
    spoke: Instant,
    /// Whether anything has been heard of the world yet.
    pub ready: bool,
}

impl Guest {
    pub fn new(link: Link) -> Self {
        let now = Instant::now();
        Self { link, picture: Picture::default(), glide: 1.0, heard: now, spoke: now, ready: false }
    }

    /// Takes in all that has come. Returns what happened, or why it is over.
    pub fn listen(
        &mut self,
        session: &mut Session,
        environment: &mut Environment,
        world: &mut World,
    ) -> Result<Events, String> {
        let mut events = Events::default();
        let mut begun = false;
        while let Some(message) = self.link.receive().map_err(|()| "The game was closed".to_string())? {
            self.heard = Instant::now();
            let Some(Tell::Update(update)) = decode(&message) else {
                return Err("The game sent something that makes no sense".into());
            };
            if !std::mem::replace(&mut begun, true) {
                self.picture.begin(session);
                self.glide = 0.0;
            }
            for (part, bytes) in &update.parts {
                if self.picture.take(*part, bytes, session, environment).is_none() {
                    return Err("The game sent something that makes no sense".into());
                }
            }
            if !update.blocks.is_empty() {
                world.receive(&update.blocks);
            }
            let new = update.events;
            events.broken.extend(new.broken);
            events.cues.extend(new.cues);
            events.splashes.extend(new.splashes);
            events.smoke.extend(new.smoke);
            events.died.extend(new.died);
            events.open |= new.open;
            self.ready = true;
        }
        if self.heard.elapsed() > Duration::from_secs(PATIENCE) {
            return Err("Lost the connection".into());
        }
        if self.spoke.elapsed() > Duration::from_secs(1) {
            self.say(Ask::Still);
        }
        Ok(events)
    }

    /// Moves everything one step nearer to where it was told to be.
    pub fn step(&mut self, session: &mut Session) {
        self.glide = (self.glide + GLIDE).min(1.0);
        self.picture.show(self.glide, session);
    }

    fn say(&mut self, ask: Ask) {
        self.spoke = Instant::now();
        // A lost connection shows when listening.
        self.link.send(encode(&ask));
    }

    pub fn report(&mut self, report: Report) {
        self.say(Ask::Step(report));
    }

    pub fn ask(&mut self, action: Action) {
        self.say(Ask::Do(action));
    }

    pub fn respawn(&mut self) {
        self.say(Ask::Respawn);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_near_by_are_called() {
        let at = |text| parse(text).map(|a| a.to_string());
        assert_eq!(at(" 192.168.1.5 "), Some(format!("192.168.1.5:{PORT}")));
        assert_eq!(at("127.0.0.1:99"), Some("127.0.0.1:99".into()));
        assert_eq!(at("8.8.8.8"), None);
        assert_eq!(at("example.com"), None);
        assert_eq!(at(""), None);
    }
}
