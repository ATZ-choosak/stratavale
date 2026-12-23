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
    /// Reads the list; without one the pack is empty.
    pub fn load(list: &Path) -> Self {
        std::fs::read_to_string(list).map(|text| Self::parse(&text)).unwrap_or_default()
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
        let listed = self.entries.iter().filter(|(k, _)| k == key);
        listed
            .flat_map(|(_, value)| value.split(',').map(str::trim).filter(|v| !v.is_empty()))
            .flat_map(|pattern| self.matching(pattern))
            .filter_map(|path| {
                decode(&path, rate).map_err(|e| eprintln!("sound pack: {}: {e}", path.display())).ok()
            })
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

fn decode(path: &Path, rate: f32) -> Result<Vec<f32>, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut reader = OggStreamReader::new(BufReader::new(file)).map_err(|e| e.to_string())?;
    let channels = reader.ident_hdr.audio_channels.max(1) as usize;
    let from = reader.ident_hdr.audio_sample_rate as f32;
    let mut mono = Vec::new();
    while let Some(packet) = reader.read_dec_packet_itl().map_err(|e| e.to_string())? {
        mono.extend(packet.chunks(channels).map(|c| c.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / channels as f32));
    }
    Ok(resample(&mono, from, rate))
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

#[test]
fn temp_local_list_loads() {
    let pack = Pack::load(Path::new("sound-pack.txt"));
    for (key, _) in &pack.entries {
        let clips = pack.clips(key, 44_100.0);
        let seconds: f32 = clips.iter().map(|c| c.len() as f32 / 44_100.0).sum();
        println!("{key}: {} files, {seconds:.1}s", clips.len());
        assert!(!clips.is_empty(), "{key}");
    }
    println!("entries {}", pack.entries.len());
}
