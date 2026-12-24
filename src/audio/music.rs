//! Background music for the time of day, from the player's own files
//! (`music_day=...` and so on in the sound list). Without them it is silent.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use crate::noise;

use super::pack::{self, Pack};

/// What the music should suit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Menu,
    Morning,
    Day,
    Evening,
    Night,
}

impl Mood {
    const ALL: [Mood; 5] = [Mood::Menu, Mood::Morning, Mood::Day, Mood::Evening, Mood::Night];
}

/// Seconds of quiet after a change of mood, before its music starts.
const PAUSE: f32 = 2.5;

pub type Song = Vec<[f32; 2]>;

#[derive(Default)]
pub struct Playlist {
    /// Files for each mood, in `Mood` order.
    tracks: Vec<Vec<PathBuf>>,
    mood: Option<Mood>,
    /// Seconds before the next piece.
    wait: f32,
    played: u64,
    /// A piece being read on another thread.
    loading: Option<Receiver<Song>>,
}

impl Playlist {
    pub fn new(pack: &Pack) -> Self {
        let key = |m: Mood| format!("music_{m:?}").to_lowercase();
        Self { tracks: Mood::ALL.map(|m| pack.files(&key(m))).to_vec(), ..Self::default() }
    }

    /// Whether the mood has just changed, so what is playing should fade.
    pub fn turn_to(&mut self, mood: Mood) -> bool {
        if self.mood == Some(mood) {
            return false;
        }
        self.mood = Some(mood);
        self.loading = None;
        self.wait = PAUSE;
        true
    }

    /// Call while nothing is playing; returns the next piece once it is read.
    pub fn next(&mut self, dt: f32, rate: f32) -> Option<Song> {
        if let Some(loading) = &self.loading {
            let song = loading.try_recv();
            if !matches!(song, Err(std::sync::mpsc::TryRecvError::Empty)) {
                self.loading = None;
                // A quiet spell follows every piece.
                self.wait = 20.0 + (noise::hash(self.played, 5, 6, 7) % 30) as f32;
            }
            return song.ok();
        }
        self.wait -= dt;
        if self.wait > 0.0 {
            return None;
        }
        let tracks = self.tracks.get(self.mood? as usize).filter(|t| !t.is_empty())?;
        self.played += 1;
        let path = tracks[noise::hash(self.played, 1, 2, 3) as usize % tracks.len()].clone();
        let (send, receive) = channel();
        self.loading = Some(receive);
        thread::spawn(move || match pack::decode(&path, rate) {
            Ok(song) => {
                let _ = send.send(song);
            }
            Err(e) => eprintln!("music: {}: {e}", path.display()),
        });
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_mood_is_noticed_and_no_files_means_silence() {
        let mut playlist = Playlist::new(&Pack::default());
        assert!(playlist.turn_to(Mood::Day));
        assert!(!playlist.turn_to(Mood::Day));
        assert!(playlist.turn_to(Mood::Night));
        assert!((0..100).all(|_| playlist.next(1.0, 8_000.0).is_none()));
    }
}
