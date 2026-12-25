//! Two machines in one: a host and a guest talking over the loopback address.

use std::net::SocketAddr;
use std::thread::sleep;
use std::time::{Duration, Instant};

use glam::{IVec3, Vec3};

use super::host::World as Hosted;
use super::{Calling, Guest, Host};
use crate::game::climate::Air;
use crate::game::command::{Action, PlayerId};
use crate::game::mobs::{Kind, Mob};
use crate::game::player::Input;
use crate::game::sky::{Environment, Weather};
use crate::game::vehicles::{Craft, Vehicle};
use crate::game::{Body, Buttons, Mode, SLOTS, Session, Stack};
use crate::world::World;
use crate::world::block::Block;

const TICK: f32 = 1.0 / 60.0;
const SEED: u64 = 7;
/// A deck in the sky, out of the way of whatever the land does.
const DECK: i32 = 110;

struct Side {
    session: Session,
    world: World,
    environment: Environment,
}

struct Pair {
    host: Host,
    here: Side,
    guest: Guest,
    there: Side,
    input: Input,
    buttons: Buttons,
}

fn side(mode: Mode, at: Vec3) -> Side {
    Side {
        session: Session::new(mode, at),
        world: World::new(SEED, 3),
        environment: Environment::new(0.3, Weather::Clear),
    }
}

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(60), "waited too long for {what}");
        sleep(Duration::from_millis(1));
    }
}

/// A host with a guest beside them on a stone deck.
fn meet(mode: Mode) -> Pair {
    let spawn = Vec3::new(8.5, DECK as f32 + 1.0, 8.5);
    let mut here = side(mode, spawn);
    wait("the host's land", || {
        here.world.update(spawn);
        here.world.fully_loaded(spawn)
    });
    let deck: Vec<_> = (0..16).flat_map(|x| (0..16).map(move |z| (IVec3::new(x, DECK, z), Block::Stone))).collect();
    here.world.set_blocks(&deck);

    let mut host = Host::open_at("Test", SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
    let calling = Calling::new(&format!("127.0.0.1:{}", host.port()), "Mali").unwrap();
    let mut answer = None;
    wait("the welcome", || {
        for (link, name) in host.callers() {
            let mut body = Body::from(Session::new(mode, spawn + Vec3::X * 2.0));
            body.inventory.slots = [None; SLOTS];
            let edits = here.world.edits().collect();
            host.admit(link, &name, body, &mut here.session, Hosted { name: "Test", seed: SEED, terrain: 4, edits });
        }
        answer = calling.answer();
        answer.is_some()
    });
    here.world.journal = Some(Vec::new());
    let (link, welcome) = answer.unwrap().unwrap();
    assert_eq!((welcome.id, welcome.name.as_str(), welcome.seed), (1, "Mali", SEED));
    let mut there = side(welcome.mode, welcome.position);
    there.session.id = PlayerId(welcome.id);
    there.world.load_edits(&welcome.edits);
    wait("the guest's land", || {
        there.world.update(welcome.position);
        there.world.is_loaded(welcome.position)
    });
    let (input, buttons) = Default::default();
    let mut pair = Pair { host, here, guest: Guest::new(link), there, input, buttons };
    pair.run(30);
    pair
}

impl Pair {
    /// Steps both sides, in about the time it would take.
    fn run(&mut self, steps: usize) {
        for _ in 0..steps {
            let here = &mut self.here;
            here.world.others = here.session.guests.iter().map(|g| g.player.position).collect();
            here.world.update(here.session.player.position);
            assert!(self.host.hear(&mut here.session, &here.world, Vec3::ZERO).is_empty(), "the guest was lost");
            here.session.air = Air { daylight: 1.0, weather: Weather::Clear, rain: 0.0, day: 0 };
            here.session.update(Input::default(), Buttons::default(), TICK, &mut here.world);
            here.session.guests_work(TICK, &here.world);
            let blocks = here.world.journal.replace(Vec::new()).unwrap_or_default();
            self.host.tell(&mut here.session, &here.environment, &blocks);
            here.session.broken.clear();
            here.session.cues.clear();
            sleep(Duration::from_millis(3));

            let there = &mut self.there;
            there.world.update(there.session.player.position);
            self.guest.listen(&mut there.session, &mut there.environment, &mut there.world).unwrap();
            self.guest.step(&mut there.session);
            let report = there.session.follow(self.input, self.buttons, TICK, &there.world);
            self.guest.report(report);
        }
    }

    fn body(&self) -> &Body {
        &self.here.session.guests[0]
    }
}

#[test]
fn a_guest_walks_digs_and_carries_and_both_see_it() {
    let mut pair = meet(Mode::Survival);
    let start = pair.there.session.player.position;
    pair.input.forward = true;
    pair.run(40);
    pair.input = Input::default();
    pair.run(20);
    let walked = pair.there.session.player.position;
    assert!(walked.distance(start) > 1.0, "{start} {walked}");
    assert!(pair.body().player.position.distance(walked) < 0.1);
    let seen = pair.here.session.others();
    assert_eq!((seen.len(), seen[0].name.as_str()), (1, "Mali"));
    assert_eq!(pair.there.session.peers.len(), 1, "sees the host");

    // Digs up the deck beneath, which both worlds lose.
    pair.there.session.player.pitch = -1.5;
    let pick = Some(Stack { block: Block::WoodPick, count: 1 });
    pair.here.session.guests[0].inventory.slots[0] = pick;
    pair.run(10);
    assert_eq!(pair.there.session.inventory.slots[0], pick);
    let under = (pair.there.session.player.position - Vec3::Y * 0.5).floor().as_ivec3();
    pair.buttons.attack = true;
    for _ in 0..40 {
        if pair.there.world.block(under) != Block::Stone {
            break;
        }
        pair.run(10);
    }
    pair.buttons.attack = false;
    pair.run(10);
    assert_eq!(pair.here.world.block(under), Block::Air);
    assert_eq!(pair.there.world.block(under), Block::Air);
}

#[test]
fn a_guest_moves_things_about_and_orders_that_make_no_sense_do_no_harm() {
    let mut pair = meet(Mode::Creative);
    for action in [
        Action::FillSlot(3, Block::Lumen),
        Action::MoveSlot(3, 5),
        Action::FillSlot(usize::MAX, Block::Stone),
        Action::MoveSlot(4_000_000_000, 5),
        Action::MoveSlot(5, 200),
        Action::ThrowSlot(999),
        Action::ClearSlot(999),
        Action::Craft(99_999),
        Action::Buy(77),
        Action::Sell(9_999),
        Action::Deliver(9_999),
        Action::NextJob(9_999),
        Action::Invite,
    ] {
        pair.guest.ask(action);
    }
    pair.run(20);
    let slots = pair.there.session.inventory.slots;
    assert_eq!(slots, pair.body().inventory.slots);
    assert_eq!((slots[3], slots[5].map(|s| s.block)), (None, Some(Block::Lumen)));
}

#[test]
fn a_guest_sees_animals_and_rides_a_boat_behind_the_driver() {
    let mut pair = meet(Mode::Creative);
    let at = pair.here.session.player.position;
    pair.here.session.mobs.list.push(Mob::new(Kind::Cow, at + Vec3::new(4.0, 0.0, 0.0)));
    pair.here.session.vehicles.push(Vehicle::new(Craft::Cart, at + Vec3::new(0.0, 0.0, 3.0), 0.0));
    pair.here.session.riding = Some(0);
    pair.run(20);
    assert!(pair.there.session.mobs.list.iter().any(|m| m.kind == Kind::Cow));
    let cart = pair.there.session.vehicles[0].position;
    assert!(cart.distance(pair.here.session.vehicles[0].position) < 0.2);

    pair.here.session.guests[0].riding = Some(0);
    pair.here.session.guests[0].passenger = Some(0);
    pair.run(20);
    let (driver, rider) = (pair.here.session.player.position, pair.there.session.player.position);
    assert!(driver.distance(rider) < 2.0 && driver.distance(rider) > 0.4, "{driver} {rider}");

    // Stepping off puts the guest back on their own feet, where the host says.
    pair.input.descend = true;
    pair.run(4);
    pair.input.descend = false;
    pair.run(20);
    assert_eq!(pair.there.session.riding, None);
    assert!(pair.there.session.player.position.distance(pair.body().player.position) < 0.2);
}

#[test]
fn a_guest_who_dies_wakes_again_and_one_who_leaves_is_gone() {
    let mut pair = meet(Mode::Survival);
    pair.here.session.guests[0].vitals.hurt(100.0);
    pair.run(10);
    assert!(pair.there.session.vitals.dead());
    assert!(!pair.here.session.vitals.dead());
    pair.here.session.guests[0].home = Some(IVec3::new(3, DECK + 1, 3));
    pair.guest.respawn();
    pair.run(20);
    assert!(!pair.there.session.vitals.dead());
    assert!(pair.there.session.player.position.distance(Vec3::new(3.5, DECK as f32 + 1.0, 3.5)) < 1.0);

    let Pair { mut host, mut here, guest, .. } = pair;
    drop(guest);
    let mut left = Vec::new();
    wait("the guest to be missed", || {
        left.extend(host.hear(&mut here.session, &here.world, Vec3::ZERO));
        !left.is_empty()
    });
    assert!(here.session.part_with(left[0], &here.world).is_some());
    assert!(here.session.others().is_empty());
}

#[test]
fn a_game_near_by_is_found_and_a_stranger_is_not_let_in() {
    let mut host = Host::open_at("Home base", SocketAddr::from(([127, 0, 0, 1], 0))).unwrap();
    // Another game running on this machine has the place already.
    if host.answer_at(SocketAddr::from(([127, 0, 0, 1], super::PORT))) {
        let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let mut search = super::Search::with(socket, &["127.0.0.1"]).unwrap();
        wait("an answer", || {
            assert!(host.callers().is_empty());
            search.look();
            !search.found().is_empty()
        });
        let found = search.found();
        assert_eq!((found.len(), found[0].world.as_str(), found[0].players, found[0].fits), (1, "Home base", 1, true));
        assert_eq!(found[0].address, format!("127.0.0.1:{}", host.port()));
    }

    // Something else altogether gets hung up on, however long it says it is.
    for words in [&b"GET / HTTP/1.1\r\n\r\n"[..], &[5, 0, 0, 0, 1, 2, 3, 4, 5]] {
        use std::io::{Read, Write};
        let mut stranger = std::net::TcpStream::connect(("127.0.0.1", host.port())).unwrap();
        stranger.set_read_timeout(Some(Duration::from_millis(2))).unwrap();
        stranger.write_all(words).unwrap();
        wait("being hung up on", || {
            assert!(host.callers().is_empty());
            !matches!(stranger.read(&mut [0; 8]), Err(e) if e.kind() == std::io::ErrorKind::TimedOut
                || e.kind() == std::io::ErrorKind::WouldBlock)
        });
    }
}

#[test]
fn a_night_passes_only_once_everyone_is_in_bed() {
    let mut pair = meet(Mode::Survival);
    let nap = |x| crate::game::Nap { foot: IVec3::new(x, DECK + 1, 2), ahead: IVec3::X, age: 0.0 };
    pair.here.session.nap = Some(nap(2));
    pair.run(400);
    assert!(!pair.here.session.slept && pair.here.session.nap.is_some(), "the guest is still up");
    pair.here.session.guests[0].nap = Some(nap(6));
    pair.run(400);
    assert!(pair.here.session.slept);
    assert!(pair.there.session.nap.is_none());
}
