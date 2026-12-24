//! An optional folder of the player's own sounds, used instead of the made
//! ones. `sound-pack.txt` names the folder and which files stand for what:
//!
//! ```text
//! folder=C:/my sounds
//! stone=dig/stone*.ogg
//! step_stone=step/stone*.ogg
//! pig=pig1.ogg, pig2.ogg
//! ```

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use lewton::inside_ogg::OggStreamReader;

#[derive(Default)]
pub struct Pack {
    folder: PathBuf,
    entries: Vec<(String, String)>,
}

impl Pack {
    /// Reads the list; without one the pack is empty. A relative `folder` is
    /// taken from where the list is, not from where the game was started.
    pub fn load(list: &Path) -> Self {
        let mut pack = std::fs::read_to_string(list).map(|text| Self::parse(&text)).unwrap_or_default();
        if let Some(beside) = list.parent() {
            pack.folder = beside.join(&pack.folder);
        }
        pack
    }

    fn parse(text: &str) -> Self {
        let mut pack = Self::default();
        let lines = text.lines().map(str::trim).filter(|l| !l.starts_with('#'));
        for (key, value) in lines.filter_map(|l| l.split_once('=')) {
            match key.trim() {
                "folder" => pack.folder = PathBuf::from(value.trim()),
                key => pack.entries.push((key.to_lowercase(), value.trim().to_string())),
            }
        }
        pack
    }

    /// The files listed for `key`, decoded to mono at `rate`. Files that are
    /// missing or unreadable are skipped with a note.
    pub fn clips(&self, key: &str, rate: f32) -> Vec<Vec<f32>> {
        let mono = |frames: Vec<[f32; 2]>| frames.into_iter().map(|[l, r]| (l + r) * 0.5).collect();
        self.files(key)
            .into_iter()
            .filter_map(|path| {
                decode(&path, rate).map(mono).map_err(|e| eprintln!("sound pack: {}: {e}", path.display())).ok()
            })
            .collect()
    }

    /// The files listed for `key`.
    pub fn files(&self, key: &str) -> Vec<PathBuf> {
        let listed = self.entries.iter().filter(|(k, _)| k == key);
        listed
            .flat_map(|(_, value)| value.split(',').map(str::trim).filter(|v| !v.is_empty()))
            .flat_map(|pattern| self.matching(pattern))
            .collect()
    }

    /// `pattern` is a file below the folder; one `*` in its name matches any text.
    fn matching(&self, pattern: &str) -> Vec<PathBuf> {
        let path = self.folder.join(pattern);
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let Some((start, end)) = name.split_once('*') else { return vec![path] };
        let Some(entries) = path.parent().and_then(|dir| std::fs::read_dir(dir).ok()) else {
            eprintln!("sound pack: no folder for {pattern}");
            return Vec::new();
        };
        let mut found: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                name.len() >= start.len() + end.len() && name.starts_with(start) && name.ends_with(end)
            })
            .collect();
        found.sort();
        found
    }
}

/// A whole file as left and right frames at `rate`.
pub fn decode(path: &Path, rate: f32) -> Result<Vec<[f32; 2]>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut reader = OggStreamReader::new(BufReader::new(file)).map_err(|e| e.to_string())?;
    let channels = reader.ident_hdr.audio_channels.max(1) as usize;
    let from = reader.ident_hdr.audio_sample_rate as f32;
    let (mut left, mut right) = (Vec::new(), Vec::new());
    while let Some(packet) = reader.read_dec_packet_itl().map_err(|e| e.to_string())? {
        for frame in packet.chunks(channels) {
            left.push(frame[0] as f32 / 32768.0);
            right.push(frame[frame.len().min(2) - 1] as f32 / 32768.0);
        }
    }
    let (left, right) = (resample(&left, from, rate), resample(&right, from, rate));
    Ok(left.into_iter().zip(right).map(|(l, r)| [l, r]).collect())
}

fn resample(samples: &[f32], from: f32, to: f32) -> Vec<f32> {
    if samples.is_empty() || from == to {
        return samples.to_vec();
    }
    let step = from / to;
    (0..(samples.len() as f32 / step) as usize)
        .map(|i| {
            let at = i as f32 * step;
            let j = (at as usize).min(samples.len() - 1);
            let next = samples[(j + 1).min(samples.len() - 1)];
            samples[j] + (next - samples[j]) * at.fract()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_read_and_missing_files_are_skipped() {
        let pack = Pack::parse("# mine\nfolder = nowhere\nStone = a.ogg, b*.ogg\n");
        assert_eq!(pack.folder, PathBuf::from("nowhere"));
        assert!(pack.clips("stone", 8_000.0).is_empty());
        assert!(pack.clips("pig", 8_000.0).is_empty());
        assert_eq!(resample(&[0.0, 1.0], 1.0, 2.0), [0.0, 0.5, 1.0, 1.0]);
    }
}
