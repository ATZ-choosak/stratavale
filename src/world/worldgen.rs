//! Procedural terrain: heightmap, biomes, rock layers, ores, caves and plants.
//!
//! Everything is a pure function of the seed and world coordinates, so chunks
//! can be generated in any order on any thread and still line up.

use crate::noise::{Perlin, hash};
use crate::world::block::Block;
use crate::world::chunk::{Chunk, ChunkPos, HEIGHT, SEA_LEVEL, SIZE};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Biome {
    Ocean,
    Beach,
    Plains,
    Forest,
    Desert,
    Snowfield,
    Mountains,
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
pub const TERRAIN: u32 = 2;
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
        }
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

        Column { height, biome, cold, snow_line }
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
                    if h < SEA_LEVEL - 9 {
                        Block::Gravel
                    } else {
                        Block::Sand
                    }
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
                Biome::Plains | Biome::Forest => {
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

        for lz in 0..SIZE {
            for lx in 0..SIZE {
                let (x, z) = (ox + lx, oz + lz);
                let col = self.column(x, z);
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

        self.plant(&mut chunk, pos);
        self.cover(&mut chunk, pos);
        chunk
    }

    /// Places every plant whose shape touches this chunk, including plants
    /// rooted just outside it.
    fn plant(&self, chunk: &mut Chunk, pos: ChunkPos) {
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
                self.plant_at(chunk, (ox, oz), x, z, r >> 16);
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
            _ => matches!(soil, Block::Grass | Block::Snow),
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
            Biome::Desert => {
                for dy in 1..=2 + (variant % 3) as i32 {
                    put(x, ground + dy, z, Block::Cactus);
                }
            }
            // Cold lowland keeps its pines.
            _ if col.cold || matches!(col.biome, Biome::Snowfield | Biome::Mountains) => {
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
                let leaves = if variant.is_multiple_of(11) { Block::AmberLeaves } else { Block::Leaves };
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
    fn cover(&self, chunk: &mut Chunk, pos: ChunkPos) {
        for lz in 0..SIZE {
            for lx in 0..SIZE {
                let (x, z) = (pos.0 * SIZE + lx, pos.1 * SIZE + lz);
                let col = self.column(x, z);
                let (tufts, flowers) = match col.biome {
                    Biome::Plains => (160, 30),
                    Biome::Forest => (90, 14),
                    Biome::Mountains => (50, 10),
                    _ => continue,
                };
                let y = col.height;
                if y + 1 >= HEIGHT || chunk.get(lx, y, lz) != Block::Grass || chunk.get(lx, y + 1, lz) != Block::Air {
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
        assert_eq!(counts.len(), 7, "{counts:?}");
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
                            seen.insert(b as u8);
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
            assert!(seen.contains(&(b as u8)), "missing {b:?}");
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
                            if b.is_plant() {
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
