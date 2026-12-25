//! Keeps the chunks around the player loaded, doing the heavy work on threads.

pub mod block;
pub mod camp;
pub mod chunk;
pub mod crops;
pub mod deep;
pub mod fluid;
pub mod mesher;
pub mod shapes;
pub mod village;
pub mod worldgen;

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;

use glam::{IVec3, Vec3};

use crate::world::block::{Block, Crop};
use crate::world::chunk::{Chunk, ChunkPos, HEIGHT, SIZE};
use crate::world::mesher::{ChunkMesh, Neighborhood};
use crate::world::worldgen::{Column, WorldGen};

/// A mesh request; the version tells stale results apart after edits.
type MeshJob = (ChunkPos, u64, Box<Neighborhood>);

enum Job {
    Generate(ChunkPos),
    Mesh(MeshJob),
}

enum Done {
    Generated(ChunkPos, Box<Chunk>),
    Meshed(ChunkPos, u64, ChunkMesh),
    /// Meshes for one edit, applied together so no seams flash.
    Edited(Vec<(ChunkPos, u64, ChunkMesh)>),
}

pub enum MeshEvent {
    Upload(ChunkPos, ChunkMesh),
    Remove(ChunkPos),
}

/// Chunks are looked up many thousand times a frame, so their positions get
/// a hash that is only quick.
#[derive(Default, Clone, Copy)]
pub struct PosHasher(u64);

impl Hasher for PosHasher {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_i32(i32::from(b));
        }
    }

    fn write_i32(&mut self, n: i32) {
        self.0 = (self.0.rotate_left(5) ^ u64::from(n as u32)).wrapping_mul(0x517C_C1B7_2722_0A95);
    }
}

type Quick = BuildHasherDefault<PosHasher>;

pub struct World {
    pub generator: Arc<WorldGen>,
    pub radius: i32,
    chunks: HashMap<ChunkPos, Arc<Chunk>, Quick>,
    meshed: HashSet<ChunkPos, Quick>,
    generating: HashSet<ChunkPos, Quick>,
    meshing: HashSet<ChunkPos, Quick>,
    /// The offsets in view and those to generate, for the radius they were
    /// worked out for.
    discs: (i32, Arc<[ChunkPos]>, Arc<[ChunkPos]>),
    /// Player changes, re-applied whenever a chunk is generated again.
    edits: HashMap<ChunkPos, HashMap<(i32, i32, i32), Block>>,
    versions: HashMap<ChunkPos, u64>,
    /// Meshed chunks whose lighting is out of date.
    stale: HashSet<ChunkPos>,
    /// Where other players are: the ground round them is kept, not drawn.
    pub others: Vec<Vec3>,
    /// Changes made since last taken, kept only when someone wants them.
    pub journal: Option<Vec<(IVec3, Block)>>,
    jobs: Sender<Job>,
    /// A dedicated thread so edits never wait behind world loading.
    urgent: Sender<Vec<MeshJob>>,
    done: Receiver<Done>,
    max_in_flight: usize,
}

/// Whether `block` can stand on `below`.
pub fn supported(block: Block, below: Block) -> bool {
    match block.crop() {
        // Mushrooms take to plain earth too.
        Some((Crop::Mushroom, _)) => below == Block::Dirt || below.soil().is_some(),
        Some(_) => below.soil().is_some(),
        None if block == Block::Kelp && below == Block::Kelp => true,
        None if block.is_plant() => below.supports_plants(),
        None => below.is_solid(),
    }
}

pub fn chunk_of(pos: Vec3) -> ChunkPos {
    ((pos.x.floor() as i32).div_euclid(SIZE), (pos.z.floor() as i32).div_euclid(SIZE))
}

/// How many chunks round another player are kept loaded.
const OTHERS_RADIUS: i32 = 6;

fn dist2(a: ChunkPos, b: ChunkPos) -> i32 {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)
}

/// Offsets within a circle of `radius` chunks, nearest first.
fn disc(radius: i32) -> Vec<ChunkPos> {
    let mut out: Vec<ChunkPos> = (-radius..=radius)
        .flat_map(|z| (-radius..=radius).map(move |x| (x, z)))
        .filter(|&p| dist2(p, (0, 0)) <= radius * radius + radius)
        .collect();
    out.sort_by_key(|&p| dist2(p, (0, 0)));
    out
}

impl World {
    pub fn new(seed: u64, radius: i32) -> Self {
        Self::with_terrain(seed, radius, worldgen::TERRAIN)
    }

    pub fn with_terrain(seed: u64, radius: i32, terrain: u32) -> Self {
        let generator = Arc::new(WorldGen::with_version(seed, terrain));
        let (job_tx, job_rx) = channel::<Job>();
        let (done_tx, done_rx) = channel::<Done>();
        let job_rx = Arc::new(Mutex::new(job_rx));
        let workers = thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(1).max(1);

        for _ in 0..workers {
            let (rx, tx, generator) = (job_rx.clone(), done_tx.clone(), generator.clone());
            thread::spawn(move || {
                loop {
                    // The lock is released before the job runs.
                    let job = rx.lock().expect("job queue").recv();
                    let Ok(job) = job else { break };
                    let done = match job {
                        Job::Generate(pos) => Done::Generated(pos, Box::new(generator.generate(pos))),
                        Job::Mesh((pos, version, around)) => {
                            Done::Meshed(pos, version, mesher::build(&around, pos.0 * SIZE, pos.1 * SIZE))
                        }
                    };
                    if tx.send(done).is_err() {
                        break;
                    }
                }
            });
        }

        let (urgent_tx, urgent_rx) = channel::<Vec<MeshJob>>();
        thread::spawn(move || {
            while let Ok(mut batch) = urgent_rx.recv() {
                // Flowing water edits faster than meshes are built: skip to
                // the newest request for each chunk.
                while let Ok(newer) = urgent_rx.try_recv() {
                    batch.retain(|(pos, ..)| newer.iter().all(|(p, ..)| p != pos));
                    batch.extend(newer);
                }
                let meshes = batch
                    .into_iter()
                    .map(|(pos, version, around)| (pos, version, mesher::build(&around, pos.0 * SIZE, pos.1 * SIZE)))
                    .collect();
                if done_tx.send(Done::Edited(meshes)).is_err() {
                    break;
                }
            }
        });

        Self {
            generator,
            radius,
            chunks: HashMap::default(),
            meshed: HashSet::default(),
            generating: HashSet::default(),
            meshing: HashSet::default(),
            discs: (radius, disc(radius).into(), disc(radius + 2).into()),
            edits: HashMap::new(),
            versions: HashMap::new(),
            stale: HashSet::new(),
            others: Vec::new(),
            journal: None,
            jobs: job_tx,
            urgent: urgent_tx,
            done: done_rx,
            max_in_flight: workers * 2,
        }
    }

    /// Collects finished work, unloads far chunks and queues new jobs.
    pub fn update(&mut self, player: Vec3) -> Vec<MeshEvent> {
        let center = chunk_of(player);
        let mut events = Vec::new();
        let keep = (self.radius + 3).pow(2);
        let others: Vec<ChunkPos> = self.others.iter().map(|&p| chunk_of(p)).collect();
        let near = |pos: ChunkPos| {
            dist2(pos, center) <= keep || others.iter().any(|&o| dist2(pos, o) <= (OTHERS_RADIUS + 2).pow(2))
        };

        while let Ok(done) = self.done.try_recv() {
            match done {
                Done::Generated(pos, mut chunk) => {
                    self.generating.remove(&pos);
                    if near(pos) {
                        for (&(x, y, z), &block) in self.edits.get(&pos).into_iter().flatten() {
                            chunk.set(x, y, z, block);
                        }
                        for &(x, y, z) in self.edits.get(&pos).into_iter().flat_map(|e| e.keys()) {
                            if y + 1 < HEIGHT
                                && chunk.get(x, y + 1, z).needs_support()
                                && !supported(chunk.get(x, y + 1, z), chunk.get(x, y, z))
                            {
                                let left = chunk.get(x, y + 1, z).remains();
                                chunk.set(x, y + 1, z, left);
                            }
                        }
                        self.chunks.insert(pos, Arc::from(chunk));
                    }
                }
                Done::Meshed(pos, version, mesh) => {
                    self.meshing.remove(&pos);
                    if version == self.version(pos) && dist2(pos, center) <= keep {
                        self.meshed.insert(pos);
                        events.push(MeshEvent::Upload(pos, mesh));
                    } else if self.meshed.contains(&pos) {
                        self.stale.insert(pos);
                    }
                }
                Done::Edited(meshes) => {
                    for (pos, version, mesh) in meshes {
                        if version == self.version(pos) && dist2(pos, center) <= keep {
                            self.meshed.insert(pos);
                            events.push(MeshEvent::Upload(pos, mesh));
                        }
                    }
                }
            }
        }

        self.chunks.retain(|&pos, _| near(pos));
        let draw_limit = self.radius * self.radius + self.radius;
        self.meshed.retain(|&pos| {
            let visible = dist2(pos, center) <= draw_limit;
            if !visible {
                events.push(MeshEvent::Remove(pos));
            }
            visible
        });

        self.stale.retain(|pos| self.meshed.contains(pos));
        let stale: Vec<ChunkPos> = self.stale.iter().copied().collect();
        for pos in stale {
            if self.meshing.len() >= self.max_in_flight {
                break;
            }
            if !self.meshing.contains(&pos)
                && let Some(around) = self.neighborhood(pos)
            {
                self.stale.remove(&pos);
                self.meshing.insert(pos);
                let _ = self.jobs.send(Job::Mesh((pos, self.version(pos), Box::new(around))));
            }
        }

        if self.discs.0 != self.radius {
            self.discs = (self.radius, disc(self.radius).into(), disc(self.radius + 2).into());
        }
        let (_, view, wider) = self.discs.clone();
        // Short queues keep the order responsive when the player moves.
        for offset in view.iter() {
            if self.meshing.len() >= self.max_in_flight {
                break;
            }
            let pos = (center.0 + offset.0, center.1 + offset.1);
            if self.meshed.contains(&pos) || self.meshing.contains(&pos) {
                continue;
            }
            if let Some(around) = self.neighborhood(pos) {
                self.meshing.insert(pos);
                let _ = self.jobs.send(Job::Mesh((pos, self.version(pos), Box::new(around))));
            }
        }
        // Meshing needs a ring of neighbours one chunk beyond the view radius.
        for offset in wider.iter() {
            if self.generating.len() >= self.max_in_flight {
                break;
            }
            let pos = (center.0 + offset.0, center.1 + offset.1);
            if !self.chunks.contains_key(&pos) && !self.generating.contains(&pos) {
                self.generating.insert(pos);
                let _ = self.jobs.send(Job::Generate(pos));
            }
        }
        for other in others {
            for offset in disc(OTHERS_RADIUS) {
                if self.generating.len() >= self.max_in_flight {
                    return events;
                }
                let pos = (other.0 + offset.0, other.1 + offset.1);
                if !self.chunks.contains_key(&pos) && !self.generating.contains(&pos) {
                    self.generating.insert(pos);
                    let _ = self.jobs.send(Job::Generate(pos));
                }
            }
        }
        events
    }

    fn version(&self, pos: ChunkPos) -> u64 {
        self.versions.get(&pos).copied().unwrap_or(0)
    }

    /// Changes blocks and queues the affected meshes, returning how many
    /// changed. The bedrock floor and unloaded areas cannot be changed.
    pub fn set_blocks(&mut self, changes: &[(IVec3, Block)]) -> usize {
        let mut count = 0;
        // Chunks whose lighting changed, and those whose faces did.
        let mut lit: HashSet<ChunkPos> = HashSet::new();
        let mut faces: HashSet<ChunkPos> = HashSet::new();
        for &(p, block) in changes {
            if p.y < 1 || p.y >= HEIGHT {
                continue;
            }
            let pos = (p.x.div_euclid(SIZE), p.z.div_euclid(SIZE));
            let (x, z) = (p.x.rem_euclid(SIZE), p.z.rem_euclid(SIZE));
            let Some(chunk) = self.chunks.get_mut(&pos) else { continue };
            Arc::make_mut(chunk).set(x, p.y, z, block);
            self.edits.entry(pos).or_default().insert((x, p.y, z), block);
            count += 1;
            if let Some(journal) = &mut self.journal {
                journal.push((p, block));
            }

            let touches = |d: i32, local: i32| d == 0 || (d == -1 && local == 0) || (d == 1 && local == SIZE - 1);
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let neighbor = (pos.0 + dx, pos.1 + dz);
                    lit.insert(neighbor);
                    if touches(dx, x) && touches(dz, z) {
                        faces.insert(neighbor);
                    }
                }
            }
        }

        for &pos in &lit {
            *self.versions.entry(pos).or_default() += 1;
        }
        let mut batch = Vec::new();
        for &pos in &lit {
            if !self.meshed.contains(&pos) {
                continue;
            }
            match self.neighborhood(pos) {
                Some(n) if faces.contains(&pos) => {
                    self.stale.remove(&pos);
                    batch.push((pos, self.version(pos), Box::new(n)));
                }
                _ => {
                    self.stale.insert(pos);
                }
            }
        }
        if !batch.is_empty() {
            let _ = self.urgent.send(batch);
        }
        count
    }

    /// Every block that differs from the generated world.
    pub fn edits(&self) -> impl Iterator<Item = (IVec3, Block)> + '_ {
        self.edits.iter().flat_map(|(&(cx, cz), cells)| {
            cells.iter().map(move |(&(x, y, z), &block)| (IVec3::new(cx * SIZE + x, y, cz * SIZE + z), block))
        })
    }

    /// Applies saved changes. Call before any chunk has been generated.
    pub fn load_edits(&mut self, edits: &[(IVec3, Block)]) {
        for &(p, block) in edits {
            if (1..HEIGHT).contains(&p.y) {
                let pos = (p.x.div_euclid(SIZE), p.z.div_euclid(SIZE));
                let local = (p.x.rem_euclid(SIZE), p.y, p.z.rem_euclid(SIZE));
                self.edits.entry(pos).or_default().insert(local, block);
            }
        }
    }

    /// Changes made on another machine, wherever they are.
    pub fn receive(&mut self, changes: &[(IVec3, Block)]) {
        self.load_edits(changes);
        self.set_blocks(changes);
    }

    fn neighborhood(&self, pos: ChunkPos) -> Option<Neighborhood> {
        let mut found: Vec<Arc<Chunk>> = Vec::with_capacity(9);
        for dz in -1..=1 {
            for dx in -1..=1 {
                found.push(self.chunks.get(&(pos.0 + dx, pos.1 + dz))?.clone());
            }
        }
        let mut it = found.into_iter();
        Some(std::array::from_fn(|_| std::array::from_fn(|_| it.next().expect("nine chunks"))))
    }

    /// True once every chunk in view has a mesh.
    pub fn fully_loaded(&self, player: Vec3) -> bool {
        let center = chunk_of(player);
        disc(self.radius).iter().all(|o| self.meshed.contains(&(center.0 + o.0, center.1 + o.1)))
    }

    pub fn is_loaded(&self, pos: Vec3) -> bool {
        self.chunks.contains_key(&chunk_of(pos))
    }

    fn chunk_at(&self, x: i32, z: i32) -> Option<&Chunk> {
        self.chunks.get(&(x.div_euclid(SIZE), z.div_euclid(SIZE))).map(|c| &**c)
    }

    /// Whether something opaque lies at or above `p`.
    pub fn roofed(&self, p: IVec3) -> bool {
        self.chunk_at(p.x, p.z).is_none_or(|c| c.roof(p.x.rem_euclid(SIZE), p.z.rem_euclid(SIZE)) > p.y)
    }

    /// Height below which a column is out of the rain. None where unloaded.
    pub fn cover(&self, x: i32, z: i32) -> Option<i32> {
        self.chunk_at(x, z).map(|c| c.cover(x.rem_euclid(SIZE), z.rem_euclid(SIZE)))
    }

    /// The lie of the land, remembered where a chunk is loaded.
    pub fn column(&self, x: i32, z: i32) -> Column {
        self.chunk_at(x, z).and_then(|c| c.columns.as_ref()).map_or_else(
            || self.generator.column(x, z),
            |c| c[(z.rem_euclid(SIZE) * SIZE + x.rem_euclid(SIZE)) as usize],
        )
    }

    /// Everything that gives light within `reach` of a point sideways.
    pub fn lamps_near(&self, at: IVec3, reach: i32) -> impl Iterator<Item = IVec3> + '_ {
        let span = move |v: i32| (v - reach).div_euclid(SIZE)..=(v + reach).div_euclid(SIZE);
        span(at.z).flat_map(move |cz| span(at.x).map(move |cx| (cx, cz))).flat_map(move |(cx, cz)| {
            let lamps = self.chunks.get(&(cx, cz)).map_or(&[][..], |c| c.lamps());
            lamps.iter().map(move |&(x, y, z)| IVec3::new(cx * SIZE + x, y, cz * SIZE + z))
        })
    }

    /// Block at a world position; unloaded areas act as solid rock.
    pub fn block(&self, p: IVec3) -> Block {
        if p.y >= HEIGHT {
            return Block::Air;
        }
        if p.y < 0 {
            return Block::Bedrock;
        }
        match self.chunks.get(&(p.x.div_euclid(SIZE), p.z.div_euclid(SIZE))) {
            Some(chunk) => chunk.get(p.x.rem_euclid(SIZE), p.y, p.z.rem_euclid(SIZE)),
            None => Block::Bedrock,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn settle(world: &mut World, at: Vec3) {
        let start = Instant::now();
        while !world.fully_loaded(at) || !world.is_loaded(at) {
            world.update(at);
            assert!(start.elapsed() < Duration::from_secs(60), "world did not load");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn edits_survive_unloading_and_remesh_the_chunk() {
        let mut world = World::new(5, 3);
        let home = Vec3::new(8.0, 100.0, 8.0);
        settle(&mut world, home);
        let cell = IVec3::new(8, 110, 8);
        assert_eq!(world.set_blocks(&[(cell, Block::Stone)]), 1);

        // The edited chunk is meshed again with the new block in it.
        let start = Instant::now();
        'wait: loop {
            for event in world.update(home) {
                if let MeshEvent::Upload((0, 0), mesh) = event
                    && mesh.solid.vertices.iter().any(|v| v.position[1] == 111.0)
                {
                    break 'wait;
                }
            }
            assert!(start.elapsed() < Duration::from_secs(30), "no new mesh");
            thread::sleep(Duration::from_millis(1));
        }

        settle(&mut world, Vec3::new(2000.0, 100.0, 2000.0));
        assert!(!world.is_loaded(home));
        settle(&mut world, home);
        assert_eq!(world.block(cell), Block::Stone);
    }

    #[test]
    fn the_floor_cannot_be_removed() {
        let mut world = World::new(5, 3);
        settle(&mut world, Vec3::ZERO);
        assert_eq!(world.set_blocks(&[(IVec3::ZERO, Block::Air)]), 0);
    }
}
