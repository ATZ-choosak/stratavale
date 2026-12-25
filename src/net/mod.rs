//! Playing together over a local network. One machine, the host, runs the
//! world and all its rules; the others walk about on their own and are told
//! how everything else stands. See `game::session::company`.

mod guest;
mod host;
mod link;
mod message;
mod search;
mod view;
mod wire;

#[cfg(test)]
mod tests;

pub use guest::{Calling, Guest};
pub use host::{Host, World as Hosted};
pub use message::Welcome;
pub use search::{Found, Search};

use std::net::Ipv4Addr;

/// Where games are looked for, over UDP, and joined, over TCP.
pub const PORT: u16 = 27430;
/// The most people in one world, the host included.
pub const PLAYERS: usize = 4;
pub const NAME_LIMIT: usize = 14;
/// Seconds without a word before the other side counts as gone.
const PATIENCE: u64 = 15;

/// Only machines near by are talked to, never the open internet.
fn is_near(ip: Ipv4Addr) -> bool {
    // The last kind is what private networks between homes use.
    let shared = ip.octets()[0] == 100 && ip.octets()[1] & 0xC0 == 64;
    ip.is_private() || ip.is_loopback() || ip.is_link_local() || shared
}

/// A name with only what the font can show, and never empty.
pub fn tidy_name(name: &str) -> String {
    let known = |c: &char| *c == ' ' || c.is_ascii_graphic() && crate::ui::font::glyph(*c) != [0; 7];
    let name: String = name.chars().filter(known).take(NAME_LIMIT).collect();
    let name = name.trim();
    if name.is_empty() { "Player".to_string() } else { name.to_string() }
}
