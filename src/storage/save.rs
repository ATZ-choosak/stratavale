//! Saved worlds on disk. Each world is a folder with `world.txt` (seed, mode,
//! player) and `edits.bin` (every block that differs from the generated world).

use crate::game::colony::{Colony, Job, Settler};
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use glam::{IVec3, Vec3};

use crate::game::mobs;
use crate::game::sky::Weather;
use crate::game::vehicles::{Craft, MAX_PARTS, Part, Vehicle, couple_all};
use crate::game::{CHEST_SLOTS, Chest, Market, Mode, SLOTS, Stack};
use crate::noise;
use crate::storage::settings::Settings;
use crate::world::block::Block;
use crate::world::worldgen::TERRAIN;

const MAGIC: &[u8; 4] = b"SVE2";
const RECORD: usize = 14;
/// Files from before block ids took two bytes.
const OLD_MAGIC: &[u8; 4] = b"SVE1";

#[derive(Clone, Debug, PartialEq)]
pub struct WorldMeta {
    pub name: String,
    pub seed: u64,
    pub mode: Mode,
    /// Seconds since 1970, for listing the newest first.
    pub played: u64,
    /// Time of day, 0..1.
    pub time: f32,
    pub weather: Weather,
    /// None until the world has been entered once.
    pub position: Option<Vec3>,
    pub yaw: f32,
    pub pitch: f32,
    pub flying: bool,
    pub health: f32,
    pub air: f32,
    pub selected: usize,
    pub slots: Vec<(usize, Stack)>,
    /// Carts and boats, with what they carry.
    pub vehicles: Vec<Vehicle>,
    /// The balloon being flown when the game was left.
    pub aboard: Option<usize>,
    /// Storage chests with something in them, and where they stand.
    pub chests: Vec<(IVec3, Chest)>,
    /// Couplings between blocks, made with the wrench.
    pub links: Vec<(IVec3, IVec3)>,
    pub food: f32,
    pub coins: u32,
    /// The foot of the bed the player calls home.
    pub home: Option<IVec3>,
    /// Camps by cell, and what has been done about each.
    pub camps: HashMap<(i32, i32), u8>,
    /// What the villages remember.
    pub market: Market,
    pub colony: Option<Colony>,
    /// Days gone by.
    pub day: u32,
    /// Which terrain rules the world was made with.
    pub terrain: u32,
    /// Smelting left in the last lump of coal.
    pub heat: u32,
    /// Splashes in the watering can.
    pub water: u32,
    /// Tutorial goals and achievements, one bit each.
    pub goals: u32,
    pub earned: u32,
    /// The recipe kept on screen.
    pub pinned: Option<Block>,
}

impl WorldMeta {
    pub fn new(name: &str, seed: u64, mode: Mode) -> Self {
        Self {
            name: name.to_string(),
            seed,
            mode,
            played: now(),
            time: 0.08,
            weather: Weather::Clear,
            position: None,
            yaw: 0.0,
            pitch: -0.25,
            flying: false,
            health: 20.0,
            air: 10.0,
            selected: 0,
            slots: Vec::new(),
            vehicles: Vec::new(),
            aboard: None,
            chests: Vec::new(),
            links: Vec::new(),
            food: 20.0,
            coins: 0,
            camps: HashMap::new(),
            home: None,
            market: Market::default(),
            colony: None,
            day: 0,
            terrain: TERRAIN,
            heat: 0,
            water: 0,
            goals: 0,
            earned: 0,
            pinned: None,
        }
    }

    fn to_text(&self) -> String {
        let mut text = format!(
            "name={}\nseed={}\nmode={}\nplayed={}\ntime={}\nweather={}\nyaw={}\npitch={}\nflying={}\nhealth={}\nair={}\nselected={}\n",
            self.name,
            self.seed,
            self.mode.name(),
            self.played,
            self.time,
            self.weather.name(),
            self.yaw,
            self.pitch,
            self.flying,
            self.health,
            self.air,
            self.selected,
        );
        if let Some(i) = self.aboard {
            text += &format!("aboard={i}\n");
        }
        text += &format!("food={}\nday={}\nterrain={}\n", self.food, self.day, self.terrain);
        text += &format!("water={}\n", self.water);
        text += &format!("coins={}\n", self.coins);
        let mut sold: Vec<_> = self.market.sold.iter().collect();
        sold.sort();
        for (((x, z), id), n) in sold {
            text += &format!("sold={x},{z},{id},{n}\n");
        }
        if let Some(p) = self.home {
            text += &format!("home={},{},{}\n", p.x, p.y, p.z);
        }
        if let Some(c) = &self.colony {
            let b = c.board;
            text += &format!("colony={},{},{},{},{},{}\n", b.x, b.y, b.z, c.day, c.since, c.warmth);
            for s in &c.settlers {
                text += &format!("settler={},{},{},{},{}\n", s.bed.x, s.bed.y, s.bed.z, s.job as u8, s.hungry);
            }
            for p in &c.chests {
                text += &format!("store={},{},{}\n", p.x, p.y, p.z);
            }
            for (block, cells) in &c.plots {
                text += &format!("plot={},{cells}\n", *block as u16);
            }
        }
        let mut camps: Vec<_> = self.camps.iter().collect();
        camps.sort();
        for ((x, z), flags) in camps {
            text += &format!("camp={x},{z},{flags}\n");
        }
        let mut done: Vec<_> = self.market.done.iter().collect();
        done.sort();
        for ((x, z), day, i) in done {
            text += &format!("job={x},{z},{day},{i}\n");
        }
        text += &format!("heat={}\ngoals={}\nearned={}\n", self.heat, self.goals, self.earned);
        if let Some(block) = self.pinned {
            text += &format!("pinned={}\n", block as u16);
        }
        if let Some(p) = self.position {
            text += &format!("position={},{},{}\n", p.x, p.y, p.z);
        }
        for (slot, stack) in &self.slots {
            text += &format!("slot={slot},{},{}\n", stack.block as u16, stack.count);
        }
        for (i, v) in self.vehicles.iter().enumerate() {
            let (p, item) = (v.position, v.kind.item() as u16);
            text += &format!("vehicle={item},{},{},{},{},{},{}\n", p.x, p.y, p.z, v.yaw, v.health, v.ox as u8);
            if v.fuel > 0.0 {
                text += &format!("fuel={i},{}\n", v.fuel);
            }
            if v.kind == Craft::Built {
                text += &format!("wired={i},{}\n", v.free_steer as u8);
                for (a, b) in &v.links {
                    text += &format!("wire={i},{a},{b}\n");
                }
                for (seat, kind) in &v.riders {
                    let kind = mobs::Kind::ALL.iter().position(|k| k == kind).unwrap_or(0);
                    text += &format!("rider={i},{seat},{kind}\n");
                }
            }
            for part in &v.parts {
                let (p, id) = (part.at, part.block as u16);
                text += &format!("part={i},{},{},{},{id}\n", p.x, p.y, p.z);
            }
            for (slot, stack) in v.cargo.iter().enumerate().filter_map(|(s, c)| c.map(|c| (s, c))) {
                text += &format!("cargo={i},{slot},{},{}\n", stack.block as u16, stack.count);
            }
        }
        for (a, b) in &self.links {
            text += &format!("link={},{},{},{},{},{}\n", a.x, a.y, a.z, b.x, b.y, b.z);
        }
        for (at, chest) in &self.chests {
            for (slot, stack) in chest.iter().enumerate().filter_map(|(s, c)| c.map(|c| (s, c))) {
                text += &format!("chest={},{},{},{slot},{},{}\n", at.x, at.y, at.z, stack.block as u16, stack.count);
            }
        }
        text
    }

    /// None if the essential fields are missing.
    fn from_text(text: &str) -> Option<Self> {
        let mut meta = Self::new("", 0, Mode::Survival);
        // A file that does not say is from before there was a choice.
        meta.terrain = 1;
        let (mut has_name, mut has_seed) = (false, false);
        // Machines that say how they are coupled.
        let mut wired = Vec::new();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match key {
                "name" => {
                    meta.name = value.to_string();
                    has_name = true;
                }
                "seed" => {
                    meta.seed = value.parse().ok()?;
                    has_seed = true;
                }
                "mode" => meta.mode = if value == "Creative" { Mode::Creative } else { Mode::Survival },
                "played" => meta.played = value.parse().unwrap_or(0),
                "time" => meta.time = value.parse().unwrap_or(meta.time),
                "weather" => meta.weather = Weather::from_name(value).unwrap_or_default(),
                // Saves from before there were storms and snow.
                "raining" if value == "true" => meta.weather = Weather::Rain,
                "yaw" => meta.yaw = value.parse().unwrap_or(0.0),
                "pitch" => meta.pitch = value.parse().unwrap_or(0.0),
                "flying" => meta.flying = value == "true",
                "health" => meta.health = value.parse().unwrap_or(20.0),
                "air" => meta.air = value.parse().unwrap_or(10.0),
                "food" => meta.food = value.parse().unwrap_or(20.0),
                "day" => meta.day = value.parse().unwrap_or(0),
                "terrain" => meta.terrain = value.parse().unwrap_or(1),
                "heat" => meta.heat = value.parse().unwrap_or(0),
                "water" => meta.water = value.parse().unwrap_or(0),
                "coins" => meta.coins = value.parse().unwrap_or(0),
                "sold" => {
                    let parts: Vec<i64> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [x, z, id, n] = parts[..] {
                        meta.market.sold.insert(((x as i32, z as i32), id as u16), n as u32);
                    }
                }
                "home" => {
                    let parts: Vec<i32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [x, y, z] = parts[..] {
                        meta.home = Some(IVec3::new(x, y, z));
                    }
                }
                // The colony's own lines follow the one that founds it.
                "colony" | "settler" | "store" | "plot" => {
                    let parts: Vec<i64> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    let at = |x: i64, y: i64, z: i64| IVec3::new(x as i32, y as i32, z as i32);
                    match (key, &parts[..], meta.colony.as_mut()) {
                        ("colony", &[x, y, z, day, since, warmth], _) => {
                            let mut colony = Colony::new(at(x, y, z), day as u32);
                            colony.since = since as u32;
                            colony.warmth = warmth as u32;
                            meta.colony = Some(colony);
                        }
                        ("settler", &[x, y, z, job, hungry], Some(c)) => {
                            let job = Job::ALL.get(job as usize).copied().unwrap_or(Job::Farmer);
                            c.settlers.push(Settler { bed: at(x, y, z), job, hungry: hungry as u8 });
                        }
                        ("store", &[x, y, z], Some(c)) => c.chests.push(at(x, y, z)),
                        ("plot", &[id, cells], Some(c)) => {
                            if let Some(block) = u16::try_from(id).ok().and_then(Block::from_id) {
                                c.plots.push((block, cells as u32));
                            }
                        }
                        _ => {}
                    }
                }
                "camp" => {
                    let parts: Vec<i64> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [x, z, flags] = parts[..] {
                        meta.camps.insert((x as i32, z as i32), flags as u8);
                    }
                }
                "job" => {
                    let parts: Vec<i64> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [x, z, day, i] = parts[..] {
                        meta.market.done.insert(((x as i32, z as i32), day as u32, i as usize));
                    }
                }
                "goals" => meta.goals = value.parse().unwrap_or(0),
                "earned" => meta.earned = value.parse().unwrap_or(0),
                "pinned" => meta.pinned = value.parse().ok().and_then(Block::from_id),
                "selected" => meta.selected = value.parse().unwrap_or(0).min(8),
                "position" => {
                    let parts: Vec<f32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [x, y, z] = parts[..] {
                        meta.position = Some(Vec3::new(x, y, z));
                    }
                }
                "slot" => {
                    let parts: Vec<u32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [slot, id, count] = parts[..]
                        && (slot as usize) < SLOTS
                        && let Some(block) = u16::try_from(id).ok().and_then(Block::from_id)
                        && count > 0
                    {
                        meta.slots.push((slot as usize, Stack { block, count }));
                    }
                }
                "vehicle" => {
                    let parts: Vec<f32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [item, x, y, z, yaw, health, ox] = parts[..]
                        && let Some(block) = Block::from_id(item as u16)
                        && let Some(kind) = Craft::of(block).or((block == Block::BuildLift).then_some(Craft::Built))
                    {
                        let mut vehicle = Vehicle::new(kind, Vec3::new(x, y, z), yaw);
                        vehicle.health = health;
                        vehicle.ox = ox > 0.0;
                        meta.vehicles.push(vehicle);
                    }
                }
                // These follow the line of the vehicle they belong to.
                "fuel" => {
                    let parts: Vec<f32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [vehicle, fuel] = parts[..]
                        && let Some(vehicle) = meta.vehicles.get_mut(vehicle as usize)
                    {
                        vehicle.fuel = fuel;
                    }
                }
                "part" => {
                    let parts: Vec<f32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [vehicle, x, y, z, id] = parts[..]
                        && let Some(vehicle) = meta.vehicles.get_mut(vehicle as usize)
                        && vehicle.parts.len() < MAX_PARTS
                        && let Some(block) = Block::from_id(id as u16)
                    {
                        vehicle.parts.push(Part { at: Vec3::new(x, y, z), block });
                    }
                }
                "aboard" => meta.aboard = value.parse().ok(),
                "wired" | "wire" | "rider" => {
                    let parts: Vec<usize> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    let Some(vehicle) = parts.first().and_then(|&i| meta.vehicles.get_mut(i)) else { continue };
                    match (key, &parts[1..]) {
                        ("wired", &[free]) => {
                            vehicle.free_steer = free > 0;
                            wired.push(parts[0]);
                        }
                        ("wire", &[a, b]) => vehicle.links.push((a as u16, b as u16)),
                        ("rider", &[seat, kind]) => {
                            let kind = mobs::Kind::ALL.get(kind).copied();
                            vehicle.riders.extend(kind.map(|k| (seat as u16, k)));
                        }
                        _ => {}
                    }
                }
                "link" => {
                    let p: Vec<i32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [ax, ay, az, bx, by, bz] = p[..] {
                        meta.links.push((IVec3::new(ax, ay, az), IVec3::new(bx, by, bz)));
                    }
                }
                "cargo" => {
                    let parts: Vec<u32> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [vehicle, slot, id, count] = parts[..]
                        && let Some(vehicle) = meta.vehicles.get_mut(vehicle as usize)
                        && let Some(into) = vehicle.cargo.get_mut(slot as usize)
                        && let Some(block) = u16::try_from(id).ok().and_then(Block::from_id)
                        && count > 0
                    {
                        *into = Some(Stack { block, count });
                    }
                }
                "chest" => {
                    let parts: Vec<i64> = value.split(',').filter_map(|v| v.parse().ok()).collect();
                    if let [x, y, z, slot, id, count] = parts[..]
                        && let Ok(slot) = usize::try_from(slot)
                        && slot < CHEST_SLOTS
                        && let Some(block) = u16::try_from(id).ok().and_then(Block::from_id)
                        && let Ok(count @ 1..) = u32::try_from(count)
                    {
                        let at = IVec3::new(x as i32, y as i32, z as i32);
                        let index = meta.chests.iter().position(|(p, _)| *p == at).unwrap_or_else(|| {
                            meta.chests.push((at, [None; CHEST_SLOTS]));
                            meta.chests.len() - 1
                        });
                        meta.chests[index].1[slot] = Some(Stack { block, count });
                    }
                }
                _ => {}
            }
        }
        for (i, v) in meta.vehicles.iter_mut().enumerate() {
            if v.kind == Craft::Built && !wired.contains(&i) {
                couple_all(v);
            }
        }
        (has_name && has_seed).then_some(meta)
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Turns what was typed into a seed: a number is used as is, other text is
/// hashed, and nothing at all picks a random one.
pub fn seed_from_text(text: &str) -> u64 {
    let text = text.trim();
    if text.is_empty() {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        return noise::hash(nanos, 1, 2, 3) % 1_000_000_000;
    }
    text.parse().unwrap_or_else(|_| text.bytes().fold(0, |h, b| noise::hash(h, b as i32, 0, 0)))
}

fn encode_edits(edits: &[(IVec3, Block)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + edits.len() * RECORD);
    out.extend_from_slice(MAGIC);
    for (p, block) in edits {
        for v in [p.x, p.y, p.z] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&(*block as u16).to_le_bytes());
    }
    out
}

fn decode_edits(data: &[u8]) -> io::Result<Vec<(IVec3, Block)>> {
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "the block file is damaged");
    let (body, size) = match (data.strip_prefix(MAGIC), data.strip_prefix(OLD_MAGIC)) {
        (Some(body), _) => (body, RECORD),
        (_, Some(body)) => (body, RECORD - 1),
        _ => return Err(bad()),
    };
    if body.len() % size != 0 {
        return Err(bad());
    }
    body.chunks_exact(size)
        .map(|r| {
            let int = |i: usize| i32::from_le_bytes([r[i], r[i + 1], r[i + 2], r[i + 3]]);
            let id = u16::from_le_bytes([r[12], *r.get(13).unwrap_or(&0)]);
            Ok((IVec3::new(int(0), int(4), int(8)), Block::from_id(id).ok_or_else(bad)?))
        })
        .collect()
}

/// Writes through a temporary file so a crash cannot leave half a save.
fn write_safely(path: &Path, data: &[u8]) -> io::Result<()> {
    let temp = path.with_extension("tmp");
    fs::write(&temp, data)?;
    fs::rename(&temp, path)
}

const GUEST: &str = "guest_";

/// The file of the visitor called `name`. Anything but plain letters and
/// digits is spelled as numbers, so that no name can lead elsewhere.
fn guest_file(name: &str) -> String {
    let plain = |b: u8| match b {
        b'a'..=b'z' | b'0'..=b'9' => (b as char).to_string(),
        _ => format!("-{b:02x}"),
    };
    format!("{GUEST}{}.txt", name.to_ascii_lowercase().bytes().map(plain).collect::<String>())
}

pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// The `saves` folder of the project when run from its build output,
    /// otherwise next to the program.
    pub fn default_location() -> Self {
        let exe = std::env::current_exe().unwrap_or_default();
        let project = exe.ancestors().skip(1).find(|p| p.join("Cargo.toml").is_file());
        let base = project.or_else(|| exe.parent()).map(Path::to_path_buf).unwrap_or_default();
        Self::new(base.join("saves"))
    }

    /// Where the player's own sound list goes, beside the saves folder.
    pub fn sound_list(&self) -> PathBuf {
        self.root.with_file_name("sound-pack.txt")
    }

    pub fn settings(&self) -> Settings {
        fs::read_to_string(self.root.join("settings.txt"))
            .map_or_else(|_| Settings::default(), |t| Settings::from_text(&t))
    }

    pub fn write_settings(&self, settings: &Settings) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        write_safely(&self.root.join("settings.txt"), settings.to_text().as_bytes())
    }

    /// Saved worlds as (folder, details), most recently played first.
    pub fn list(&self) -> Vec<(PathBuf, WorldMeta)> {
        let mut worlds: Vec<(PathBuf, WorldMeta)> = fs::read_dir(&self.root)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let text = fs::read_to_string(entry.path().join("world.txt")).ok()?;
                Some((entry.path(), WorldMeta::from_text(&text)?))
            })
            .collect();
        worlds.sort_by(|a, b| b.1.played.cmp(&a.1.played).then_with(|| a.0.cmp(&b.0)));
        worlds
    }

    pub fn create(&self, meta: &WorldMeta) -> io::Result<PathBuf> {
        // Folder names keep only safe characters.
        let stem: String =
            meta.name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
        let stem = if stem.is_empty() { "world".to_string() } else { stem };
        fs::create_dir_all(&self.root)?;
        for n in 1..10_000 {
            // The "w_" prefix also avoids names Windows reserves, like "con".
            let dir = self.root.join(format!("w_{stem}_{n}"));
            match fs::create_dir(&dir) {
                Ok(()) => {
                    self.write(&dir, meta, &[])?;
                    return Ok(dir);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other("too many worlds with this name"))
    }

    pub fn write(&self, dir: &Path, meta: &WorldMeta, edits: &[(IVec3, Block)]) -> io::Result<()> {
        let mut meta = meta.clone();
        meta.played = now();
        write_safely(&dir.join("edits.bin"), &encode_edits(edits))?;
        write_safely(&dir.join("world.txt"), meta.to_text().as_bytes())
    }

    pub fn load(&self, dir: &Path) -> io::Result<(WorldMeta, Vec<(IVec3, Block)>)> {
        let text = fs::read_to_string(dir.join("world.txt"))?;
        let meta = WorldMeta::from_text(&text)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "the world file is damaged"))?;
        let edits = decode_edits(&fs::read(dir.join("edits.bin"))?)?;
        Ok((meta, edits))
    }

    pub fn save_guest(&self, dir: &Path, name: &str, meta: &WorldMeta) -> io::Result<()> {
        write_safely(&dir.join(guest_file(name)), meta.to_text().as_bytes())
    }

    /// What someone who visited this world before left with.
    pub fn load_guest(&self, dir: &Path, name: &str) -> Option<WorldMeta> {
        // The line for the world's name is not used but has to be there.
        WorldMeta::from_text(&fs::read_to_string(dir.join(guest_file(name))).ok()?)
    }

    /// Removes only the files a save consists of, then the empty folder.
    pub fn delete(&self, dir: &Path) -> io::Result<()> {
        if dir.parent() != Some(&self.root) || !dir.join("world.txt").is_file() {
            return Err(io::Error::other("not a saved world"));
        }
        for file in ["world.txt", "edits.bin", "world.tmp", "edits.tmp"] {
            match fs::remove_file(dir.join(file)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        for entry in fs::read_dir(dir)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(GUEST) && (name.ends_with(".txt") || name.ends_with(".tmp")) {
                fs::remove_file(entry.path())?;
            }
        }
        fs::remove_dir(dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(tag: &str) -> Store {
        Store::new(std::env::temp_dir().join(format!("stratavale-{tag}-{}-{}", std::process::id(), now())))
    }

    #[test]
    fn a_world_survives_save_and_load() {
        let store = temp_store("save");
        let mut meta = WorldMeta::new("My World!", 42, Mode::Creative);
        let dir = store.create(&meta).unwrap();
        let second = store.create(&meta).unwrap();
        assert_ne!(dir, second);

        meta.position = Some(Vec3::new(1.5, 70.0, -3.5));
        meta.slots = vec![(3, Stack { block: Block::Lava, count: 7 })];
        meta.weather = Weather::Storm;
        let mut cart = Vehicle::new(Craft::Cart, Vec3::new(2.0, 70.0, -8.5), 1.25);
        (cart.ox, cart.health) = (true, 12.0);
        cart.cargo[26] = Some(Stack { block: Block::Corn, count: 40 });
        let mut machine = Vehicle::new(Craft::Built, Vec3::new(9.0, 64.0, 2.5), 0.0);
        machine.parts = vec![Part { at: Vec3::new(0.0, 0.5, -0.5), block: Block::DriverSeat }];
        machine.fuel = 12.5;
        machine.links = vec![(0, 0)];
        machine.riders = vec![(0, mobs::Kind::ALL[1])];
        meta.links = vec![(IVec3::ONE, IVec3::new(2, 3, 4))];
        meta.vehicles = vec![Vehicle::new(Craft::Boat, Vec3::ZERO, 0.0), cart, machine];
        meta.coins = 77;
        meta.camps.insert((3, -2), 5);
        meta.home = Some(IVec3::new(1, 70, -8));
        meta.market.sold.insert(((-2, 1), Block::Hide as u16), 9);
        meta.market.done.insert(((-2, 1), 4, 2));
        let mut colony = Colony::new(IVec3::new(8, 70, -3), 12);
        colony.since = 9;
        colony.warmth = 3;
        colony.settlers.push(Settler { bed: IVec3::new(5, 70, -3), job: Job::Cook, hungry: 1 });
        colony.chests.push(IVec3::new(-4, 63, 9));
        colony.plots.push((Block::Stone, 6));
        meta.colony = Some(colony);
        let mut chest = [None; CHEST_SLOTS];
        chest[0] = Some(Stack { block: Block::Stone, count: 12 });
        chest[26] = Some(Stack { block: Block::Arrow, count: 3 });
        meta.chests = vec![(IVec3::new(-4, 63, 9), chest)];
        let edits = vec![(IVec3::new(-20, 5, 300), Block::Water3), (IVec3::ZERO, Block::Air)];
        store.write(&dir, &meta, &edits).unwrap();

        let (mut loaded, loaded_edits) = store.load(&dir).unwrap();
        // Numbers are given out afresh each time.
        for (new, old) in loaded.vehicles.iter_mut().zip(&meta.vehicles) {
            new.id = old.id;
        }
        assert_eq!(WorldMeta { played: 0, ..loaded }, WorldMeta { played: 0, ..meta });
        assert_eq!(loaded_edits, edits);
        for (coins, name) in [(1, "Mali"), (2, "../Mali"), (3, "con")] {
            store.save_guest(&dir, name, &WorldMeta { coins, ..WorldMeta::new("", 42, Mode::Survival) }).unwrap();
        }
        let coins = |name| store.load_guest(&dir, name).map(|m| m.coins);
        assert_eq!((coins("mali"), coins("../Mali"), coins("con")), (Some(1), Some(2), Some(3)));
        assert_eq!(coins("Noon"), None);
        assert_eq!(store.list().len(), 2);

        store.delete(&dir).unwrap();
        store.delete(&second).unwrap();
        assert!(store.list().is_empty());
        assert!(store.delete(&store.root).is_err());
        fs::remove_dir(&store.root).unwrap();
    }

    #[test]
    fn seeds_from_text() {
        assert_eq!(seed_from_text(" 1234 "), 1234);
        assert_eq!(seed_from_text("hello"), seed_from_text("hello"));
        assert_ne!(seed_from_text("hello"), seed_from_text("world"));
        assert!(decode_edits(b"junk").is_err());
    }

    #[test]
    fn block_files_from_before_two_byte_ids_still_load() {
        let edits = [(IVec3::new(1, 2, -3), Block::Balloon), (IVec3::ZERO, Block::Stone)];
        assert_eq!(decode_edits(&encode_edits(&edits)).unwrap(), edits);
        let mut old = b"SVE1".to_vec();
        for v in [4_i32, 5, 6] {
            old.extend_from_slice(&v.to_le_bytes());
        }
        old.push(Block::RedSand as u8);
        assert_eq!(decode_edits(&old).unwrap(), [(IVec3::new(4, 5, 6), Block::RedSand)]);
    }
}
