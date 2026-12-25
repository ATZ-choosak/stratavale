//! Procedural terrain: heightmap, biomes, rock layers, ores, caves and plants.
//!
//! Everything is a pure function of the seed and world coordinates, so chunks
//! can be generated in any order on any thread and still line up.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use glam::IVec3;

use crate::noise::{Perlin, hash};
use crate::world::block::Block;
use crate::world::camp::{self, Camp};
use crate::world::chunk::{Chunk, ChunkPos, HEIGHT, SEA_LEVEL, SIZE};
use crate::world::deep::{self, Hold};
use crate::world::village::{self, CELL, RADIUS, Village};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Biome {
    Ocean,
    Beach,
    Plains,
    Forest,
    Desert,
    Snowfield,
    Mountains,
    // Worlds from terrain 4 on.
    Taiga,
    AutumnWood,
    Meadow,
    Savanna,
    Jungle,
    Swamp,
    Badlands,
}

impl Biome {
    pub fn name(self) -> &'static str {
        match self {
            Biome::Ocean => "Ocean",
            Biome::Beach => "Beach",
            Biome::Plains => "Plains",
            Biome::Forest => "Forest",
            Biome::Desert => "Desert",
            Biome::Snowfield => "Snowfield",
            Biome::Mountains => "Mountains",
            Biome::Taiga => "Taiga",
            Biome::AutumnWood => "Autumn wood",
            Biome::Meadow => "Meadow",
            Biome::Savanna => "Savanna",
            Biome::Jungle => "Jungle",
            Biome::Swamp => "Swamp",
            Biome::Badlands => "Badlands",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Column {
    /// Y of the highest ground block.
    pub height: i32,
    pub biome: Biome,
    pub cold: bool,
    /// Height from which the mountains here are under snow.
    pub snow_line: i32,
}

/// The terrain rules of new worlds. Saved worlds keep the ones they began with.
pub const TERRAIN: u32 = 4;
/// Cold ground at least this high is a snowfield.
const SNOWFIELD_HEIGHT: i32 = 66;
/// Lava fills caves below this height.
const LAVA_LEVEL: i32 = 9;
/// Trees are placed at most once per cell of this many blocks.
const TREE_CELL: i32 = 5;
/// How far a tree canopy reaches sideways from its trunk.
const TREE_REACH: i32 = 2;

pub struct WorldGen {
    version: u32,
    seed: u64,
    continent: Perlin,
    hills: Perlin,
    mountain: Perlin,
    temperature: Perlin,
    humidity: Perlin,
    tunnel_a: Perlin,
    tunnel_b: Perlin,
    cavern: Perlin,
    detail: Perlin,
    /// Villages already looked for, by cell.
    villages: Mutex<HashMap<(i32, i32), Option<Village>>>,
    camps: Mutex<HashMap<(i32, i32), Option<Camp>>>,
    holds: Mutex<HashMap<(i32, i32), Option<Hold>>>,
    spawn: OnceLock<(i32, i32)>,
}

fn smoothstep(lo: f64, hi: f64, x: f64) -> f64 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl WorldGen {
    #[cfg(test)]
    pub fn new(seed: u64) -> Self {
        Self::with_version(seed, TERRAIN)
    }

    pub fn with_version(seed: u64, version: u32) -> Self {
        let p = |i: u64| Perlin::new(hash(seed, i as i32, 7, 13));
        Self {
            version,
            seed,
            continent: p(1),
            hills: p(2),
            mountain: p(3),
            temperature: p(4),
            humidity: p(5),
            tunnel_a: p(6),
            tunnel_b: p(7),
            cavern: p(8),
            detail: p(9),
            villages: Mutex::default(),
            camps: Mutex::default(),
            holds: Mutex::default(),
            spawn: OnceLock::new(),
        }
    }

    /// The village in one cell of the map. Older worlds have none.
    pub fn village_in(&self, cell: (i32, i32)) -> Option<Village> {
        if self.version < 3 {
            return None;
        }
        if let Some(&known) = self.villages.lock().unwrap().get(&cell) {
            return known;
        }
        let found = village::find(self, self.seed, cell);
        self.villages.lock().unwrap().insert(cell, found);
        found
    }

    /// Villages in the cells that touch a square of `reach` around a column.
    pub fn villages_around(&self, x: i32, z: i32, reach: i32) -> Vec<Village> {
        let cells = |v: i32| (v - reach).div_euclid(CELL)..=(v + reach).div_euclid(CELL);
        cells(z).flat_map(|cz| cells(x).map(move |cx| (cx, cz))).filter_map(|c| self.village_in(c)).collect()
    }

    /// The bandit camp in one cell of the map. Older worlds have none.
    pub fn camp_in(&self, cell: (i32, i32)) -> Option<Camp> {
        if self.version < 3 {
            return None;
        }
        if let Some(&known) = self.camps.lock().unwrap().get(&cell) {
            return known;
        }
        let spawn = *self.spawn.get_or_init(|| {
            let (x, _, z) = self.find_spawn();
            (x, z)
        });
        let found = camp::find(self, self.seed, cell, spawn);
        self.camps.lock().unwrap().insert(cell, found);
        found
    }

    pub fn camps_around(&self, x: i32, z: i32, reach: i32) -> Vec<Camp> {
        let cells = |v: i32| (v - reach).div_euclid(CELL)..=(v + reach).div_euclid(CELL);
        cells(z).flat_map(|cz| cells(x).map(move |cx| (cx, cz))).filter_map(|c| self.camp_in(c)).collect()
    }

    /// The town of the sunken kingdom in one cell of the map. Every world has
    /// them: they change nothing above the sea floor.
    fn hold_in(&self, cell: (i32, i32)) -> Option<Hold> {
        if let Some(&known) = self.holds.lock().unwrap().get(&cell) {
            return known;
        }
        let found = deep::find(self, self.seed, cell);
        self.holds.lock().unwrap().insert(cell, found);
        found
    }

    pub fn holds_around(&self, x: i32, z: i32, reach: i32) -> Vec<Hold> {
        let cells = |v: i32| (v - reach).div_euclid(CELL)..=(v + reach).div_euclid(CELL);
        cells(z).flat_map(|cz| cells(x).map(move |cx| (cx, cz))).filter_map(|c| self.hold_in(c)).collect()
    }

    pub fn column(&self, x: i32, z: i32) -> Column {
        let (fx, fz) = (x as f64, z as f64);
        let sea = SEA_LEVEL as f64;

        let continent = self.continent.fbm2(fx / 520.0, fz / 520.0, 4) * 1.8;
        let hills = self.hills.fbm2(fx / 96.0, fz / 96.0, 4);
        let range = smoothstep(0.08, 0.42, self.mountain.fbm2(fx / 380.0, fz / 380.0, 3) * 1.6);
        let ridge = 1.0 - (self.mountain.fbm2(fx / 130.0 + 57.0, fz / 130.0 - 31.0, 4) * 2.0).abs();
        let ridge = ridge.max(0.0);

        // Piecewise curve: deep ocean, shelf, shore, inland.
        let base = if continent < -0.35 {
            sea - 20.0
        } else if continent < -0.15 {
            sea - 20.0 + smoothstep(-0.35, -0.15, continent) * 19.0
        } else if continent < 0.0 {
            sea - 1.0 + smoothstep(-0.15, 0.0, continent) * 4.0
        } else {
            sea + 3.0 + continent.min(1.0) * 9.0
        };
        let inland = smoothstep(-0.1, 0.2, continent);
        // Newer worlds change climate more gently, leaving a wide temperate belt.
        let scale = if self.version >= 2 { 1100.0 } else { 620.0 };
        let temperature = self.temperature.fbm2(fx / scale, fz / scale, 3) * 2.0;
        let humidity = self.humidity.fbm2(fx / 470.0, fz / 470.0, 3) * 2.0;
        // Cold country rises into highlands, which is where its snow lies.
        let highland = if self.version >= 2 { smoothstep(0.08, 0.4, -temperature) * inland * 24.0 } else { 0.0 };
        let height = base + hills * (4.0 + 10.0 * inland) + range * inland * (10.0 + 52.0 * ridge * ridge) + highland;
        let height = (height.round() as i32).clamp(6, HEIGHT - 14);

        let cold = temperature < if self.version >= 2 { -0.12 } else { -0.28 };
        // Snow needs height as well as cold, so a band of green country
        // always lies between it and any desert.
        let snowy = cold && (self.version < 2 || height >= SNOWFIELD_HEIGHT);
        let snow_line = match self.version {
            1 if cold => 66,
            1 => 88,
            _ if cold => 68,
            // No snow caps over hot country.
            _ if temperature > 0.2 => HEIGHT,
            _ => 92,
        };

        let biome = if height < SEA_LEVEL {
            Biome::Ocean
        } else if height <= SEA_LEVEL + 1 {
            Biome::Beach
        } else if range * inland > 0.35 && height > SEA_LEVEL + 20 {
            Biome::Mountains
        } else if snowy {
            Biome::Snowfield
        } else if temperature > 0.22 && humidity < 0.05 {
            Biome::Desert
        } else if humidity > 0.08 {
            Biome::Forest
        } else {
            Biome::Plains
        };

        let lowland = matches!(biome, Biome::Plains | Biome::Forest | Biome::Desert);
        let biome =
            if self.version >= 4 && lowland { self.country(x, z, height, temperature, humidity) } else { biome };

        Column { height, biome, cold, snow_line }
    }

    pub(super) fn version(&self) -> u32 {
        self.version
    }

    /// What grows on open ground of this warmth and damp.
    fn country(&self, x: i32, z: i32, height: i32, temperature: f64, humidity: f64) -> Biome {
        let patch = self.detail.noise2(x as f64 / 310.0 + 9.0, z as f64 / 310.0 - 4.0);
        if temperature > 0.18 {
            match humidity {
                h if h < -0.25 => Biome::Badlands,
                h if h < 0.02 => Biome::Desert,
                h if h < 0.18 => Biome::Savanna,
                _ => Biome::Jungle,
            }
        } else if temperature > 0.09 && humidity < 0.0 {
            Biome::Savanna
        } else if temperature < -0.07 && humidity > -0.1 {
            Biome::Taiga
        } else if humidity > 0.16 && height <= SEA_LEVEL + 5 {
            Biome::Swamp
        } else if humidity > 0.05 {
            if patch > 0.12 { Biome::AutumnWood } else { Biome::Forest }
        } else if patch < -0.15 || height >= SEA_LEVEL + 14 {
            Biome::Meadow
        } else {
            Biome::Plains
        }
    }

    /// Whether the cave system removes the rock at this position.
    pub fn is_cave(&self, x: i32, y: i32, z: i32, surface: i32) -> bool {
        if y <= 2 || y > surface {
            return false;
        }
        // Keep a roof under seas and shores so water never hangs over air.
        if surface <= SEA_LEVEL + 5 && y > surface - 8 {
            return false;
        }
        let (fx, fy, fz) = (x as f64, y as f64, z as f64);

        // Winding tunnels: the intersection of two noise "sheets".
        let a = self.tunnel_a.noise3(fx / 46.0, fy / 30.0, fz / 46.0);
        if a.abs() < 0.11 {
            let b = self.tunnel_b.noise3(fx / 46.0, fy / 30.0, fz / 46.0);
            if a * a + b * b < 0.0085 {
                return true;
            }
        }

        // Large caverns in the lower half of the world.
        if y < 44 {
            let n = self.cavern.noise3(fx / 58.0, fy / 34.0, fz / 58.0)
                + 0.45 * self.cavern.noise3(fx / 23.0 + 40.0, fy / 17.0, fz / 23.0);
            let depth_fade = smoothstep(30.0, 44.0, fy) * 0.35;
            if n > 0.48 + depth_fade {
                return true;
            }
        }
        false
    }

    /// Solid ground at a position, before caves are carved.
    fn layer_block(&self, x: i32, y: i32, z: i32, col: Column) -> Block {
        let h = col.height;
        if y == 0 || (y < 4 && hash(self.seed, x, y, z) % 4 > y as u64 - 1) {
            return Block::Bedrock;
        }

        let soil_depth = 3 + (hash(self.seed, x, 0, z) % 2) as i32;
        if y > h - soil_depth {
            let top = y == h;
            return match col.biome {
                Biome::Ocean => {
                    let bare = self.detail.noise2(x as f64 / 17.0, z as f64 / 17.0) > 0.12;
                    if h < SEA_LEVEL - 9 && (bare || !top) { Block::Gravel } else { Block::Sand }
                }
                Biome::Beach => Block::Sand,
                Biome::Desert => Block::Sand,
                Biome::Mountains => {
                    let jitter = (self.detail.noise2(x as f64 / 9.0, z as f64 / 9.0) * 5.0) as i32;
                    let capped = if self.version < 2 {
                        y > 88 + jitter || col.cold && y > 66
                    } else {
                        y > col.snow_line + jitter
                    };
                    if capped {
                        Block::Snow
                    } else if y > 76 + jitter {
                        Block::Stone
                    } else if top {
                        Block::Grass
                    } else {
                        Block::Dirt
                    }
                }
                Biome::Snowfield => {
                    if top {
                        Block::Snow
                    } else {
                        Block::Dirt
                    }
                }
                Biome::Badlands => Block::RedSand,
                Biome::Savanna => {
                    if top {
                        Block::DryGrass
                    } else {
                        Block::Dirt
                    }
                }
                Biome::Swamp => {
                    let bare = self.detail.noise2(x as f64 / 7.0, z as f64 / 7.0) > 0.2;
                    if top && !bare { Block::Grass } else { Block::Dirt }
                }
                Biome::Plains | Biome::Forest | Biome::Taiga | Biome::AutumnWood | Biome::Meadow | Biome::Jungle => {
                    if top {
                        Block::Grass
                    } else {
                        Block::Dirt
                    }
                }
            };
        }
        if col.biome == Biome::Desert && y > h - soil_depth - 6 {
            return Block::Sandstone;
        }
        // Badlands stand in bands of red and pale rock.
        if col.biome == Biome::Badlands && y > h - 24 {
            return match y.rem_euclid(7) {
                0 | 1 => Block::Sandstone,
                4 => Block::Gravel,
                _ => Block::RedSand,
            };
        }

        let deep_limit = 24 + (self.detail.noise2(x as f64 / 21.0, z as f64 / 21.0) * 8.0) as i32;
        let rock = if y < deep_limit { Block::Slate } else { Block::Stone };
        self.ore_at(x, y, z).unwrap_or(rock)
    }

    /// Ores come in small blobs: a 2x2x2 cell is chosen, then partly filled.
    fn ore_at(&self, x: i32, y: i32, z: i32) -> Option<Block> {
        let cell = hash(self.seed ^ 0x0BE5, x >> 1, y >> 1, z >> 1) % 1000;
        let ore = match cell {
            0..12 if y < 96 => Block::CoalOre,
            12..19 if y < 52 => Block::IronOre,
            19..22 if y < 26 => Block::Lumen,
            22..34 if y < 80 => Block::CopperOre,
            34..40 if y < 52 => Block::NiterOre,
            _ => return None,
        };
        (!hash(self.seed ^ 0xF00D, x, y, z).is_multiple_of(3)).then_some(ore)
    }

    pub fn generate(&self, pos: ChunkPos) -> Chunk {
        let mut chunk = Chunk::empty();
        let (ox, oz) = (pos.0 * SIZE, pos.1 * SIZE);
        let mut columns = Vec::with_capacity((SIZE * SIZE) as usize);

        for lz in 0..SIZE {
            for lx in 0..SIZE {
                let (x, z) = (ox + lx, oz + lz);
                let col = self.column(x, z);
                columns.push(col);
                for y in 0..=col.height {
                    let block = if self.is_cave(x, y, z, col.height) {
                        if y <= LAVA_LEVEL { Block::Lava } else { Block::Air }
                    } else {
                        self.layer_block(x, y, z, col)
                    };
                    chunk.set(lx, y, lz, block);
                }
                for y in col.height + 1..=SEA_LEVEL {
                    chunk.set(lx, y, lz, Block::Water);
                }
            }
        }

        let (mx, mz) = (ox + SIZE / 2, oz + SIZE / 2);
        let villages = self.villages_around(mx, mz, SIZE + RADIUS);
        let camps = self.camps_around(mx, mz, SIZE + camp::RADIUS);
        self.plant(&mut chunk, pos, &villages, &camps);
        self.cover(&mut chunk, pos, &columns);
        self.seabed(&mut chunk, pos, &columns);
        for hold in self.holds_around(mx, mz, SIZE + deep::RADIUS) {
            deep::blueprint(self, &hold, &mut |p: IVec3, block| {
                let (lx, lz) = (p.x - ox, p.z - oz);
                if (0..SIZE).contains(&lx) && (0..SIZE).contains(&lz) && (1..HEIGHT).contains(&p.y) {
                    // Whatever grew there has nothing left to stand on.
                    let mut above = p.y + 1;
                    while !block.is_solid() && above < HEIGHT && chunk.get(lx, above, lz).is_sea_life() {
                        chunk.set(lx, above, lz, Block::Water);
                        above += 1;
                    }
                    chunk.set(lx, p.y, lz, block);
                }
            });
        }
        for village in &villages {
            village::blueprint(self, village, &mut |p: IVec3, block| {
                let (lx, lz) = (p.x - ox, p.z - oz);
                if (0..SIZE).contains(&lx) && (0..SIZE).contains(&lz) && (1..HEIGHT).contains(&p.y) {
                    chunk.set(lx, p.y, lz, block);
                }
            });
        }
        for camp in &camps {
            camp::blueprint(self, camp, &mut |p: IVec3, block| {
                let (lx, lz) = (p.x - ox, p.z - oz);
                if (0..SIZE).contains(&lx) && (0..SIZE).contains(&lz) && (1..HEIGHT).contains(&p.y) {
                    chunk.set(lx, p.y, lz, block);
                }
            });
        }
        chunk.columns = Some(columns.into());
        chunk
    }

    /// Places every plant whose shape touches this chunk, including plants
    /// rooted just outside it.
    fn plant(&self, chunk: &mut Chunk, pos: ChunkPos, villages: &[Village], camps: &[Camp]) {
        let (ox, oz) = (pos.0 * SIZE, pos.1 * SIZE);
        let first_x = (ox - TREE_REACH).div_euclid(TREE_CELL);
        let last_x = (ox + SIZE - 1 + TREE_REACH).div_euclid(TREE_CELL);
        let first_z = (oz - TREE_REACH).div_euclid(TREE_CELL);
        let last_z = (oz + SIZE - 1 + TREE_REACH).div_euclid(TREE_CELL);

        for cz in first_z..=last_z {
            for cx in first_x..=last_x {
                let r = hash(self.seed ^ 0x7EE5, cx, 0, cz);
                let x = cx * TREE_CELL + (r % (TREE_CELL as u64 - 1)) as i32;
                let z = cz * TREE_CELL + ((r >> 8) % (TREE_CELL as u64 - 1)) as i32;
                // Canopies would hang into the streets.
                let built = villages.iter().any(|v| v.covers(x, z, TREE_REACH + 1))
                    || camps.iter().any(|c| c.covers(x, z, TREE_REACH));
                if !built {
                    self.plant_at(chunk, (ox, oz), x, z, r >> 16);
                }
            }
        }
    }

    fn plant_at(&self, chunk: &mut Chunk, origin: (i32, i32), x: i32, z: i32, r: u64) {
        let col = self.column(x, z);
        let chance = match col.biome {
            Biome::Forest => 75,
            Biome::Plains => 4,
            Biome::Snowfield => 16,
            Biome::Desert => 10,
            Biome::Mountains => 9,
            Biome::Ocean | Biome::Beach => 0,
            Biome::Taiga => 70,
            Biome::AutumnWood => 68,
            Biome::Meadow => 1,
            Biome::Savanna => 9,
            Biome::Jungle => 95,
            Biome::Swamp => 34,
            Biome::Badlands => 6,
        };
        if r % 100 >= chance {
            return;
        }
        let ground = col.height;
        if self.is_cave(x, ground, z, ground) {
            return;
        }
        let soil = self.layer_block(x, ground, z, col);
        let fits = match col.biome {
            Biome::Desert => soil == Block::Sand,
            Biome::Badlands => soil == Block::RedSand,
            _ => matches!(soil, Block::Grass | Block::DryGrass | Block::Snow),
        };
        if !fits {
            return;
        }

        let mut put = |x: i32, y: i32, z: i32, block: Block| {
            let (lx, lz) = (x - origin.0, z - origin.1);
            if (0..SIZE).contains(&lx) && (0..SIZE).contains(&lz) && y < HEIGHT {
                // Trunks win over leaves; nothing overwrites terrain.
                let old = chunk.get(lx, y, lz);
                if old == Block::Air || (block == Block::Wood && old != Block::Wood) {
                    chunk.set(lx, y, lz, block);
                }
            }
        };
        let variant = r >> 8;

        match col.biome {
            Biome::Savanna => {
                // A bare trunk under a flat crown.
                let trunk = 4 + (variant % 2) as i32;
                for (dy, radius) in [(trunk, 2_i32), (trunk + 1, 1)] {
                    for dz in -radius..=radius {
                        for dx in -radius..=radius {
                            if dx.abs() + dz.abs() <= radius + 1 {
                                put(x + dx, ground + dy, z + dz, Block::Leaves);
                            }
                        }
                    }
                }
                for dy in 1..=trunk {
                    put(x, ground + dy, z, Block::Wood);
                }
            }
            Biome::Jungle => {
                let trunk = 7 + (variant % 4) as i32;
                for (dy, radius) in [(trunk - 4, 1_i32), (trunk - 1, 2), (trunk, 2), (trunk + 1, 1), (trunk + 2, 0)] {
                    for dz in -radius..=radius {
                        for dx in -radius..=radius {
                            if !(radius == 2 && dx.abs() == 2 && dz.abs() == 2) {
                                put(x + dx, ground + dy, z + dz, Block::Leaves);
                            }
                        }
                    }
                }
                for dy in 1..=trunk {
                    put(x, ground + dy, z, Block::Wood);
                }
            }
            Biome::Swamp => {
                // Low, wide and trailing.
                let trunk = 3 + (variant % 2) as i32;
                for dz in -2..=2_i32 {
                    for dx in -2..=2_i32 {
                        let rim = dx.abs().max(dz.abs()) == 2;
                        if dx.abs() + dz.abs() < 4 {
                            put(x + dx, ground + trunk, z + dz, Block::Leaves);
                        }
                        if !rim {
                            put(x + dx, ground + trunk + 1, z + dz, Block::Leaves);
                        } else if hash(self.seed, x + dx, 7, z + dz).is_multiple_of(2) && dx.abs() + dz.abs() < 4 {
                            put(x + dx, ground + trunk - 1, z + dz, Block::Leaves);
                        }
                    }
                }
                for dy in 1..=trunk {
                    put(x, ground + dy, z, Block::Wood);
                }
            }
            Biome::Desert | Biome::Badlands => {
                for dy in 1..=2 + (variant % 3) as i32 {
                    put(x, ground + dy, z, Block::Cactus);
                }
            }
            // Cold lowland keeps its pines.
            _ if col.biome == Biome::Taiga
                || col.biome != Biome::AutumnWood
                    && (col.cold || matches!(col.biome, Biome::Snowfield | Biome::Mountains)) =>
            {
                let trunk = 6 + (variant % 3) as i32;
                for dy in 2..=trunk + 1 {
                    let from_top = trunk + 1 - dy;
                    let radius: i32 = if from_top == 0 { 0 } else { 1 + (from_top % 2 == 0) as i32 };
                    for dz in -radius..=radius {
                        for dx in -radius..=radius {
                            if dx.abs() + dz.abs() <= radius + radius / 2 {
                                put(x + dx, ground + dy, z + dz, Block::PineLeaves);
                            }
                        }
                    }
                }
                for dy in 1..=trunk {
                    put(x, ground + dy, z, Block::Wood);
                }
            }
            _ => {
                let trunk = 4 + (variant % 3) as i32;
                let amber = col.biome == Biome::AutumnWood && !variant.is_multiple_of(5) || variant.is_multiple_of(11);
                let leaves = if amber { Block::AmberLeaves } else { Block::Leaves };
                for dy in trunk - 2..=trunk + 1 {
                    let radius: i32 = if dy >= trunk { 1 } else { 2 };
                    for dz in -radius..=radius {
                        for dx in -radius..=radius {
                            let corner = dx.abs() == radius && dz.abs() == radius;
                            if !(corner && (dy == trunk + 1 || radius == 2)) {
                                put(x + dx, ground + dy, z + dz, leaves);
                            }
                        }
                    }
                }
                for dy in 1..=trunk {
                    put(x, ground + dy, z, Block::Wood);
                }
            }
        }
    }

    /// Grass tufts everywhere green, with flowers growing in patches.
    fn cover(&self, chunk: &mut Chunk, pos: ChunkPos, columns: &[Column]) {
        for lz in 0..SIZE {
            for lx in 0..SIZE {
                let (x, z) = (pos.0 * SIZE + lx, pos.1 * SIZE + lz);
                let col = columns[(lz * SIZE + lx) as usize];
                let (tufts, flowers) = match col.biome {
                    Biome::Plains => (160, 30),
                    Biome::Forest => (90, 14),
                    Biome::Mountains => (50, 10),
                    Biome::Taiga => (50, 4),
                    Biome::AutumnWood => (90, 10),
                    Biome::Meadow => (220, 80),
                    Biome::Savanna => (240, 3),
                    Biome::Jungle => (320, 16),
                    Biome::Swamp => (150, 6),
                    _ => continue,
                };
                let y = col.height;
                // Pools lie where the ground all round would hold them.
                if col.biome == Biome::Swamp
                    && chunk.get(lx, y, lz).is_solid()
                    && chunk.get(lx, y + 1, lz) == Block::Air
                    && self.detail.noise2(x as f64 / 11.0 - 40.0, z as f64 / 11.0) > 0.12
                    && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .all(|&(dx, dz)| self.column(x + dx, z + dz).height >= y)
                {
                    chunk.set(lx, y, lz, Block::Water);
                    continue;
                }
                if y + 1 >= HEIGHT
                    || !matches!(chunk.get(lx, y, lz), Block::Grass | Block::DryGrass)
                    || chunk.get(lx, y + 1, lz) != Block::Air
                {
                    continue;
                }
                let roll = hash(self.seed ^ 0xF10A, x, 0, z) % 1000;
                let patch = self.detail.noise2(x as f64 / 13.0 + 71.0, z as f64 / 13.0);
                let flower_chance = if patch > 0.2 { flowers * 5 } else { flowers / 5 };
                let plant = if roll < flower_chance {
                    match hash(self.seed ^ 0xC010, x.div_euclid(9), 0, z.div_euclid(9)) % 3 {
                        0 => Block::RedFlower,
                        1 => Block::YellowFlower,
                        _ => Block::BlueFlower,
                    }
                } else if roll < flower_chance + tufts {
                    Block::TallGrass
                } else {
                    continue;
                };
                chunk.set(lx, y + 1, lz, plant);
            }
        }
    }

    /// Reefs, kelp forests and meadows of grass on the floor of the sea.
    fn seabed(&self, chunk: &mut Chunk, pos: ChunkPos, columns: &[Column]) {
        for lz in 0..SIZE {
            for lx in 0..SIZE {
                let col = columns[(lz * SIZE + lx) as usize];
                let deep = SEA_LEVEL - col.height;
                if col.biome != Biome::Ocean || deep < 2 || !chunk.get(lx, col.height, lz).is_solid() {
                    continue;
                }
                let (x, z) = (pos.0 * SIZE + lx, pos.1 * SIZE + lz);
                let (fx, fz) = (x as f64, z as f64);
                let roll = hash(self.seed ^ 0x5EAB, x, 0, z);
                let (chance, pick) = (roll % 1000, (roll >> 12) % 100);
                let mut ground = col.height;

                // Corals want warm water, and light enough to see them by.
                let reef = self.detail.noise2(fx / 41.0 + 300.0, fz / 41.0) as f32;
                let warm = !col.cold && deep >= 4;
                if warm && reef > 0.1 {
                    // The rock rises in knolls toward the middle of a reef.
                    let knoll = self.detail.noise2(fx / 8.0, fz / 8.0 + 90.0) as f32;
                    let rise = ((reef - 0.1) * 14.0 + knoll * 5.0).clamp(0.0, 5.0) as i32;
                    let top = (ground + rise).min(SEA_LEVEL - 3).max(ground);
                    for y in ground..=top {
                        chunk.set(lx, y, lz, Block::CoralRock);
                    }
                    ground = top;
                    // Beds of one colour, with strays of the others.
                    let bed = hash(self.seed ^ 0xC04A, x.div_euclid(6), 0, z.div_euclid(6)) % 5;
                    let kind = if pick < 25 { u64::from(pick as u32) % 5 } else { bed };
                    let plant = match kind {
                        0 => Block::RedCoral,
                        1 => Block::PinkCoral,
                        2 => Block::GoldCoral,
                        3 => Block::BlueCoral,
                        _ => Block::SeaGrass,
                    };
                    match chance {
                        0..440 => chunk.set(lx, ground + 1, lz, plant),
                        440..465 => chunk.set(lx, ground + 1, lz, Block::GlowPolyp),
                        465..469 => chunk.set(lx, ground + 1, lz, Block::Clam),
                        _ => {}
                    }
                    continue;
                }

                let forest = self.detail.noise2(fx / 53.0 - 200.0, fz / 53.0);
                if forest > 0.1 && deep >= 7 {
                    if chance < 170 {
                        let tall = 3 + (roll >> 24) as i32 % (deep - 4);
                        for y in ground + 1..=ground + tall {
                            chunk.set(lx, y, lz, Block::Kelp);
                        }
                    } else if chance < 330 {
                        chunk.set(lx, ground + 1, lz, Block::SeaGrass);
                    }
                    continue;
                }

                let meadow = self.detail.noise2(fx / 23.0, fz / 23.0 - 150.0) > 0.0;
                let plant = match chance {
                    0..360 if meadow && deep < 18 => Block::SeaGrass,
                    360..362 => Block::Clam,
                    362..380 if deep > 12 => Block::GlowPolyp,
                    380..390 if warm => Block::GoldCoral,
                    390..398 if warm => Block::PinkCoral,
                    _ => continue,
                };
                chunk.set(lx, ground + 1, lz, plant);
            }
        }
    }

    /// A dry, walkable spot near the world origin: (x, ground y, z).
    pub fn find_spawn(&self) -> (i32, i32, i32) {
        for radius in 0..200 {
            for step in 0..(radius * 8).max(1) {
                let angle = step as f64 / (radius * 8).max(1) as f64 * std::f64::consts::TAU;
                let x = (angle.cos() * radius as f64 * 12.0) as i32;
                let z = (angle.sin() * radius as f64 * 12.0) as i32;
                let col = self.column(x, z);
                if matches!(col.biome, Biome::Plains | Biome::Forest) && !self.is_cave(x, col.height, z, col.height) {
                    return (x, col.height, z);
                }
            }
        }
        (0, self.column(0, 0).height.max(SEA_LEVEL), 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn same_seed_same_chunk() {
        let (a, b) = (WorldGen::new(7).generate((3, -2)), WorldGen::new(7).generate((3, -2)));
        for y in 0..HEIGHT {
            for z in 0..SIZE {
                for x in 0..SIZE {
                    assert_eq!(a.get(x, y, z), b.get(x, y, z));
                }
            }
        }
    }

    #[test]
    fn every_biome_appears() {
        let world = WorldGen::new(1337);
        let mut counts: HashMap<&str, u32> = HashMap::new();
        for z in (-4000..4000).step_by(40) {
            for x in (-4000..4000).step_by(40) {
                *counts.entry(world.column(x, z).biome.name()).or_default() += 1;
            }
        }
        println!("{counts:?}");
        assert_eq!(counts.len(), 14, "{counts:?}");
        assert!(counts.values().all(|&n| n > 200), "a biome is too rare: {counts:?}");
    }

    #[test]
    fn terrain_is_layered_and_has_caves() {
        let world = WorldGen::new(1337);
        let mut seen = std::collections::HashSet::new();
        let (mut underground, mut carved) = (0u32, 0u32);
        for cz in -4..4 {
            for cx in -4..4 {
                let chunk = world.generate((cx, cz));
                for z in 0..SIZE {
                    for x in 0..SIZE {
                        assert_eq!(chunk.get(x, 0, z), Block::Bedrock);
                        let surface = world.column(cx * SIZE + x, cz * SIZE + z).height;
                        for y in 4..surface - 6 {
                            underground += 1;
                            let b = chunk.get(x, y, z);
                            carved += matches!(b, Block::Air | Block::Lava) as u32;
                            seen.insert(b as u16);
                        }
                    }
                }
            }
        }
        let ratio = carved as f64 / underground as f64;
        println!("cave ratio {ratio:.3}");
        assert!((0.02..0.3).contains(&ratio), "cave ratio {ratio}");
        for b in [
            Block::Stone,
            Block::Slate,
            Block::CoalOre,
            Block::CopperOre,
            Block::IronOre,
            Block::Lumen,
            Block::NiterOre,
        ] {
            assert!(seen.contains(&(b as u16)), "missing {b:?}");
        }
    }

    #[test]
    fn plants_grow_on_grass() {
        let world = WorldGen::new(1337);
        let (sx, _, sz) = world.find_spawn();
        let (mut grass, mut tufts, mut flowers) = (0, 0, 0);
        let mut best = (0, 0, 0, 0);
        for cz in -8..8 {
            for cx in -8..8 {
                let pos = (sx.div_euclid(SIZE) + cx, sz.div_euclid(SIZE) + cz);
                let chunk = world.generate(pos);
                let mut here = 0;
                for z in 0..SIZE {
                    for x in 0..SIZE {
                        for y in 1..HEIGHT - 1 {
                            let b = chunk.get(x, y + 1, z);
                            grass += (chunk.get(x, y, z) == Block::Grass) as u32;
                            // Village beds are sown by hand.
                            if b.is_plant() && b.crop().is_none() {
                                assert_eq!(chunk.get(x, y, z), Block::Grass);
                                if b == Block::TallGrass {
                                    tufts += 1;
                                } else {
                                    flowers += 1;
                                    here += 1;
                                }
                                if here > best.0 {
                                    best = (here, pos.0 * SIZE + x, y, pos.1 * SIZE + z);
                                }
                            }
                        }
                    }
                }
            }
        }
        println!("grass {grass} tufts {tufts} flowers {flowers} best {best:?}");
        assert!(tufts > grass / 30 && flowers > 0, "{grass} {tufts} {flowers}");
    }

    #[test]
    fn villages_stand_near_spawn_and_are_built() {
        for seed in [1, 1337, 99999] {
            let world = WorldGen::new(seed);
            let (x, _, z) = world.find_spawn();
            let found = world.villages_around(x, z, 600);
            assert!(!found.is_empty(), "seed {seed}");
            let v = found[0];
            let board = v.centre + IVec3::new(village::BOARD.0, 1, village::BOARD.1);
            let pos = (board.x.div_euclid(SIZE), board.z.div_euclid(SIZE));
            let chunk = world.generate(pos);
            assert_eq!(chunk.get(board.x.rem_euclid(SIZE), board.y, board.z.rem_euclid(SIZE)), Block::JobBoard);
        }
        assert!(WorldGen::with_version(1337, 2).villages_around(0, 0, 2000).is_empty());
    }

    #[test]
    fn camps_stand_apart_from_colonies_and_hold_a_chest() {
        for seed in [1, 1337, 99999] {
            let world = WorldGen::new(seed);
            let (x, _, z) = world.find_spawn();
            let found = world.camps_around(x, z, 800);
            assert!(!found.is_empty(), "seed {seed}");
            let camp = found[0];
            for v in world.villages_around(camp.centre.x, camp.centre.z, 100) {
                assert!(!v.covers(camp.centre.x, camp.centre.z, camp::RADIUS), "seed {seed}");
            }
            let p = camp.loot();
            let chunk = world.generate((p.x.div_euclid(SIZE), p.z.div_euclid(SIZE)));
            assert_eq!(chunk.get(p.x.rem_euclid(SIZE), p.y, p.z.rem_euclid(SIZE)).base(), Block::Chest);
        }
    }

    /// Everything in the sea stands on something, in water, and towns of the
    /// sunken kingdom hold their treasure and their air.
    #[test]
    fn the_sea_is_alive_and_has_its_towns() {
        for seed in [1, 1337] {
            let world = WorldGen::new(seed);
            let holds = world.holds_around(0, 0, 1500);
            assert!(holds.len() >= 2, "seed {seed}: {holds:?}");
            let hold = holds[0];
            println!("seed {seed}: a town at {}", hold.centre);
            let mut kinds = std::collections::HashSet::new();
            let (cx, cz) = (hold.centre.x.div_euclid(SIZE), hold.centre.z.div_euclid(SIZE));
            for (dx, dz) in (-4..=4).flat_map(|dz| (-4..=4).map(move |dx| (dx, dz))) {
                let chunk = world.generate((cx + dx, cz + dz));
                for (x, z) in (0..SIZE).flat_map(|z| (0..SIZE).map(move |x| (x, z))) {
                    for y in 1..SEA_LEVEL {
                        let block = chunk.get(x, y, z);
                        if block.is_sea_life() {
                            kinds.insert(block as u16);
                            let below = chunk.get(x, y - 1, z);
                            assert!(crate::world::supported(block, below), "{block:?} on {below:?}");
                            assert!(chunk.get(x, y + 1, z).is_water() || chunk.get(x, y + 1, z).is_solid());
                        }
                    }
                }
            }
            assert!(kinds.len() >= 6, "seed {seed}: only {} kinds", kinds.len());
            let at = |p: IVec3| {
                let chunk = world.generate((p.x.div_euclid(SIZE), p.z.div_euclid(SIZE)));
                chunk.get(p.x.rem_euclid(SIZE), p.y, p.z.rem_euclid(SIZE))
            };
            assert_eq!(at(hold.loot()), Block::Chest);
            assert_eq!(at(hold.loot() + IVec3::Y), Block::Air);
            assert_eq!(at(hold.centre + IVec3::Y * 4), Block::Water, "the pool that is the way in");
        }
    }

    #[test]
    fn spawn_is_on_dry_land() {
        for seed in [1, 2, 3, 1337, 99999] {
            let world = WorldGen::new(seed);
            let (x, y, z) = world.find_spawn();
            assert!(y > SEA_LEVEL, "seed {seed}: {x} {y} {z}");
        }
    }

    #[test]
    fn snow_never_lies_beside_desert() {
        for seed in [1, 1337, 99999] {
            let world = WorldGen::new(seed);
            let at = |x: i32, z: i32| world.column(x * 16, z * 16).biome;
            let mut snow = 0;
            for z in -200..200 {
                for x in -200..200 {
                    if at(x, z) != Biome::Snowfield {
                        continue;
                    }
                    snow += 1;
                    for (dx, dz) in (-3..=3).flat_map(|dz| (-3..=3).map(move |dx| (dx, dz))) {
                        assert_ne!(at(x + dx, z + dz), Biome::Desert, "seed {seed} at {x} {z}");
                    }
                }
            }
            assert!(snow > 500, "seed {seed}: only {snow} snowy samples");
        }
    }
}
