//! Turns a chunk (plus its eight neighbours) into triangle meshes, with face
//! culling, ambient occlusion, sky light, block light and sloped fluids.

use std::collections::VecDeque;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

use crate::graphics::{fx, model, pack};
use crate::noise;
use crate::world::block::{Block, Fluid, MAT_CACTUS, MAT_GLASS, MAT_GLOW, MAT_LEAVES, MAT_PLAIN};
use crate::world::chunk::{Chunk, SIZE};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Vertex {
    pub position: [f32; 3],
    /// rgb + material id.
    pub color: [u8; 4],
    /// ambient occlusion (0..3), sky light (0..15), face index, block light.
    pub light: [u8; 4],
}

#[derive(Default)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// How many of the first indices belong to faces with no holes in them,
    /// which the graphics card can draw much faster.
    pub opaque: u32,
}

#[derive(Default)]
pub struct ChunkMesh {
    pub solid: MeshData,
    pub water: MeshData,
}

/// The 3x3 block of chunks around the one being meshed, indexed `[dz][dx]`.
pub type Neighborhood = [[Arc<Chunk>; 3]; 3];

/// Light travels at most 15 blocks, so this margin is exact.
const PAD: i32 = 15;
const WIDE: i32 = SIZE + PAD * 2;
const MAX_LIGHT: u8 = 15;
/// Daylight left at the bottom of the sea.
const DEEP_LIGHT: u8 = 9;
/// Set in a vertex's face byte when the wind should move it.
const SWAY: u8 = 8;
/// Set on faces whose colour comes from a picture; its number is in red.
const TEXTURED: u8 = 16;
/// Set on faces painted from the model atlas; red, green and blue then hold
/// the point on it, twelve bits each way.
const SKIN: u8 = 32;

struct Face {
    normal: [i32; 3],
    origin: [i32; 3],
    u: [i32; 3],
    v: [i32; 3],
}

/// Each face satisfies `u x v = normal`, giving counter-clockwise triangles.
const FACES: [Face; 6] = [
    Face { normal: [1, 0, 0], origin: [1, 0, 1], u: [0, 0, -1], v: [0, 1, 0] },
    Face { normal: [-1, 0, 0], origin: [0, 0, 0], u: [0, 0, 1], v: [0, 1, 0] },
    Face { normal: [0, 1, 0], origin: [0, 1, 1], u: [1, 0, 0], v: [0, 0, -1] },
    Face { normal: [0, -1, 0], origin: [0, 0, 0], u: [1, 0, 0], v: [0, 0, 1] },
    Face { normal: [0, 0, 1], origin: [0, 0, 1], u: [1, 0, 0], v: [0, 1, 0] },
    Face { normal: [0, 0, -1], origin: [1, 0, 0], u: [-1, 0, 0], v: [0, 1, 0] },
];

const STEPS: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

/// Padded copy of the neighbourhood, addressed in centre-chunk coordinates.
struct Volume {
    /// Height above which there is only open air.
    top: i32,
    blocks: Vec<Block>,
    sky: Vec<u8>,
    glow: Vec<u8>,
}

fn vindex(x: i32, y: i32, z: i32) -> usize {
    ((y * WIDE + z + PAD) * WIDE + x + PAD) as usize
}

fn inside(top: i32, x: i32, y: i32, z: i32) -> bool {
    (-PAD..SIZE + PAD).contains(&x) && (0..top).contains(&y) && (-PAD..SIZE + PAD).contains(&z)
}

/// Spreads light outward through open cells, losing one level per step.
fn flood(top: i32, blocks: &[Block], light: &mut [u8], mut queue: VecDeque<(i32, i32, i32)>) {
    while let Some((x, y, z)) = queue.pop_front() {
        let level = light[vindex(x, y, z)];
        for s in STEPS {
            let (nx, ny, nz) = (x + s[0], y + s[1], z + s[2]);
            if !inside(top, nx, ny, nz) {
                continue;
            }
            let n = vindex(nx, ny, nz);
            if !blocks[n].is_opaque() && light[n] + 1 < level {
                light[n] = level - 1;
                queue.push_back((nx, ny, nz));
            }
        }
    }
}

impl Volume {
    fn new(around: &Neighborhood) -> Self {
        let top = around.iter().flatten().map(|c| c.top()).max().unwrap_or(0).max(1);
        let mut blocks = Vec::with_capacity((WIDE * WIDE * top) as usize);
        for y in 0..top {
            for z in -PAD..SIZE + PAD {
                let [west, middle, east] = &around[(z.div_euclid(SIZE) + 1) as usize];
                let z = z.rem_euclid(SIZE);
                blocks.extend_from_slice(&west.row(y, z)[(SIZE - PAD) as usize..]);
                blocks.extend_from_slice(middle.row(y, z));
                blocks.extend_from_slice(&east.row(y, z)[..PAD as usize]);
            }
        }
        let mut volume = Self { top, sky: vec![0; blocks.len()], glow: vec![0; blocks.len()], blocks };
        volume.spread_sky_light();
        volume.spread_glow();
        volume
    }

    fn block(&self, x: i32, y: i32, z: i32) -> Block {
        if y >= self.top {
            Block::Air
        } else if y < 0 {
            Block::Bedrock
        } else {
            self.blocks[vindex(x, y, z)]
        }
    }

    fn light(&self, x: i32, y: i32, z: i32) -> (u8, u8) {
        if y >= self.top {
            (MAX_LIGHT, 0)
        } else if y < 0 {
            (0, 0)
        } else {
            let i = vindex(x, y, z);
            (self.sky[i], self.glow[i])
        }
    }

    fn spread_sky_light(&mut self) {
        // Straight down first: full light until something gets in the way.
        for z in -PAD..SIZE + PAD {
            for x in -PAD..SIZE + PAD {
                let mut level = MAX_LIGHT;
                let mut depth = 0;
                for y in (0..self.top).rev() {
                    let i = vindex(x, y, z);
                    if self.blocks[i].is_opaque() {
                        break;
                    }
                    // Clear water dims slowly, and never to nothing.
                    if self.blocks[i].is_water() {
                        depth += 1;
                        if depth % 3 == 0 && level > DEEP_LIGHT {
                            level -= 1;
                        }
                    } else if self.blocks[i].is_leaves() {
                        level = level.saturating_sub(1);
                    }
                    self.sky[i] = level;
                }
            }
        }

        // Then sideways and into overhangs.
        let mut queue = VecDeque::new();
        for y in 0..self.top {
            for z in -PAD..SIZE + PAD {
                for x in -PAD..SIZE + PAD {
                    let level = self.sky[vindex(x, y, z)];
                    if level < 2 {
                        continue;
                    }
                    let spreads = STEPS.iter().any(|s| {
                        let (nx, ny, nz) = (x + s[0], y + s[1], z + s[2]);
                        inside(self.top, nx, ny, nz) && {
                            let n = vindex(nx, ny, nz);
                            !self.blocks[n].is_opaque() && self.sky[n] + 1 < level
                        }
                    });
                    if spreads {
                        queue.push_back((x, y, z));
                    }
                }
            }
        }
        flood(self.top, &self.blocks, &mut self.sky, queue);
    }

    /// Light from lava and crystals.
    fn spread_glow(&mut self) {
        let mut queue = VecDeque::new();
        for y in 0..self.top {
            for z in -PAD..SIZE + PAD {
                for x in -PAD..SIZE + PAD {
                    let i = vindex(x, y, z);
                    let level = self.blocks[i].emission();
                    if level > 0 {
                        self.glow[i] = level;
                        queue.push_back((x, y, z));
                    }
                }
            }
        }
        flood(self.top, &self.blocks, &mut self.glow, queue);
    }

    /// Ambient occlusion (0 = darkest), sky light and block light for one
    /// corner of a face.
    fn corner(&self, front: [i32; 3], du: [i32; 3], dv: [i32; 3]) -> (u8, u8, u8) {
        let at = |a: i32, b: i32| {
            (front[0] + du[0] * a + dv[0] * b, front[1] + du[1] * a + dv[1] * b, front[2] + du[2] * a + dv[2] * b)
        };
        // Leaves let light through but still shade the corners around them.
        let opaque = |(x, y, z): (i32, i32, i32)| {
            let block = self.block(x, y, z);
            block.is_opaque() || block.is_leaves()
        };
        let side1 = opaque(at(1, 0));
        let side2 = opaque(at(0, 1));
        let diagonal = opaque(at(1, 1));
        let ao = if side1 && side2 { 0 } else { 3 - (side1 as u8 + side2 as u8 + diagonal as u8) };

        // Smooth lighting: average the open cells touching this corner.
        let (mut sky, mut glow, mut count) = (0u32, 0u32, 0u32);
        let mut add = |(x, y, z): (i32, i32, i32)| {
            let (s, g) = self.light(x, y, z);
            sky += s as u32;
            glow += g as u32;
            count += 1;
        };
        add(at(0, 0));
        if !side1 {
            add(at(1, 0));
        }
        if !side2 {
            add(at(0, 1));
        }
        if !diagonal && !(side1 && side2) {
            add(at(1, 1));
        }
        (ao, (sky / count) as u8, (glow / count) as u8)
    }

    /// Surface height 0..1 of a fluid at one corner of a cell, averaged over
    /// the four cells that share it so neighbouring surfaces always meet.
    fn surface(&self, fluid: Fluid, x: i32, y: i32, z: i32, cx: i32, cz: i32) -> f32 {
        let (mut sum, mut count) = (0.0, 0.0);
        for dz in [cz - 1, cz] {
            for dx in [cx - 1, cx] {
                let (nx, nz) = (x + dx, z + dz);
                let block = self.block(nx, y, nz);
                if self.block(nx, y + 1, nz).fluid().is_some_and(|(f, _)| f == fluid) {
                    return 1.0;
                }
                match block.fluid() {
                    Some((f, level)) if f == fluid => {
                        sum += (8 - level) as f32 / 9.0;
                        count += 1.0;
                    }
                    None if block == Block::Air => count += 1.0,
                    _ => {}
                }
            }
        }
        (sum / f32::max(count, 1.0)).max(0.08)
    }
}

/// Adds the parts of a model that `shown` picks, placed in the world by the
/// matrix it gives them.
fn modelled(
    mesh: &mut MeshData,
    name: &str,
    (sky, glow): (u8, u8),
    material: u8,
    shown: impl Fn(&str) -> Option<Mat4>,
) {
    let Some(model) = model::model(name) else { return };
    for part in &model.parts {
        let Some(at) = shown(&part.name) else { continue };
        let material = if part.name.starts_with("glow") { MAT_GLOW } else { material };
        let top = part.faces.iter().flat_map(|f| &f.corners).map(|c| c.y).fold(f32::MIN, f32::max);
        let sways = part.name.starts_with("sway");
        let drifts = part.name.starts_with("flow");
        for face in &part.faces {
            let n = at.transform_vector3(face.normal());
            let size = n.abs();
            let direction = if size.x >= size.y && size.x >= size.z {
                (n.x < 0.0) as u8
            } else if size.y >= size.z {
                2 + (n.y < 0.0) as u8
            } else {
                4 + (n.z < 0.0) as u8
            };
            let base = mesh.vertices.len() as u32;
            for (corner, uv) in face.corners.iter().zip(&face.uv) {
                let (u, v) = (uv.x.round() as u32, uv.y.round() as u32);
                let sway = if drifts || sways && corner.y > top - 0.001 { SWAY } else { 0 };
                mesh.vertices.push(Vertex {
                    position: at.transform_point3(*corner).to_array(),
                    color: [(u >> 4) as u8, (v >> 4) as u8, (u & 15) as u8 | ((v & 15) << 4) as u8, material],
                    light: [3, sky, direction | SKIN | sway, glow],
                });
            }
            for triangle in face.triangles() {
                mesh.indices.extend(triangle.map(|i| base + i as u32));
            }
        }
    }
}

/// A plant or other block with a shape of its own.
fn shaped(mesh: &mut MeshData, at: [i32; 3], block: Block, (below, above): (Block, Block), light: (u8, u8)) {
    let cell = Mat4::from_translation(Vec3::new(at[0] as f32, at[1] as f32, at[2] as f32));
    // A number that stays the same for one place.
    let seed = noise::hash(0x91A7, at[0], at[1], at[2]);
    let middle = Vec3::new(0.5, 0.0, 0.5);
    // Turns about the middle of the cell, so that no two beds look alike.
    let turned = |quarters: u64| {
        cell * Mat4::from_translation(middle)
            * Mat4::from_rotation_y(quarters as f32 * std::f32::consts::FRAC_PI_2)
            * Mat4::from_translation(-middle)
    };
    let name = fx::block_model(block);
    match block {
        Block::Cactus => {
            let low = cell * Mat4::from_translation(Vec3::Y * ((seed / 31 % 4) as f32 * 0.08 - 0.12));
            modelled(mesh, &name, light, MAT_CACTUS, |part| match part {
                "middle" => (above == Block::Cactus).then_some(cell),
                "tip" => (above != Block::Cactus).then_some(cell),
                "flower" => (above != Block::Cactus && seed.is_multiple_of(3)).then_some(cell),
                "arm" => (below == Block::Cactus && seed % 5 < 3).then(|| {
                    let turn = turned(seed / 7 % 4);
                    low * cell.inverse() * turn
                }),
                _ => Some(cell),
            });
        }
        _ if block.crop().is_some() => {
            let turn = turned(seed % 4);
            modelled(mesh, &name, light, MAT_PLAIN, |_| Some(turn));
        }
        _ if block.is_sea_life() => {
            let turn = turned(seed % 4);
            modelled(mesh, &name, light, MAT_PLAIN, |_| Some(turn));
        }
        // The game draws an open chest itself.
        _ if block == Block::ChestOpen => {}
        _ if block.bed_state().is_some() => {
            let Some((quarter, head)) = block.bed_state() else { return };
            let placed = turned((4 - quarter as u64) % 4);
            let half = if head { "head" } else { "foot" };
            modelled(mesh, &name, light, MAT_PLAIN, |part| (part == half).then_some(placed));
        }
        _ if block.door_state().is_some() => {
            let Some((quarter, open, top)) = block.door_state() else { return };
            // Open, it swings on its hinge to lie along the side.
            let hinge = Vec3::new(0.08, 0.0, 0.03);
            let swing = if open {
                Mat4::from_translation(hinge)
                    * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2)
                    * Mat4::from_translation(-hinge)
            } else {
                Mat4::IDENTITY
            };
            let placed = turned((4 - quarter as u64) % 4) * swing;
            let half = if top { "top" } else { "bottom" };
            modelled(mesh, &name, light, MAT_PLAIN, |part| (part == half).then_some(placed));
        }
        _ => {
            let placed = turned((4 - block.quarter() as u64) % 4);
            modelled(mesh, &name, light, MAT_PLAIN, |_| Some(placed));
        }
    }
}

/// Two crossed cards, each with a front and a back.
fn plant(mesh: &mut MeshData, [x, y, z]: [i32; 3], block: Block, (sky, glow): (u8, u8)) {
    let (mut rgb, material) = block.appearance(0);
    let mut textured = 0;
    if let Some(layer) = pack::layer(block, 0) {
        rgb[0] = layer;
        textured = TEXTURED;
    }
    const LO: f32 = 0.12;
    const HI: f32 = 0.88;
    let height = 0.999;
    for [(x0, z0), (x1, z1)] in [[(LO, LO), (HI, HI)], [(LO, HI), (HI, LO)]] {
        let base = mesh.vertices.len() as u32;
        for (px, pz, up) in [(x0, z0, false), (x1, z1, false), (x1, z1, true), (x0, z0, true)] {
            // Lit like the ground; only the tips move in the wind.
            let face = 2 | textured | if up { SWAY } else { 0 };
            mesh.vertices.push(Vertex {
                position: [x as f32 + px, y as f32 + if up { height } else { 0.0 }, z as f32 + pz],
                color: [rgb[0], rgb[1], rgb[2], material],
                light: [3, sky, face, glow],
            });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|i| base + i));
    }
}

/// Builds the meshes for the centre chunk, in world coordinates.
pub fn build(around: &Neighborhood, world_x: i32, world_z: i32) -> ChunkMesh {
    let volume = Volume::new(around);
    let mut mesh = ChunkMesh::default();
    // Leaves, plants and glass, added after everything else.
    let mut holes: Vec<u32> = Vec::new();

    for y in 0..around[1][1].top() {
        for z in 0..SIZE {
            for x in 0..SIZE {
                let mut block = volume.block(x, y, z);
                if block == Block::Air {
                    continue;
                }
                if matches!(block, Block::Torch | Block::Cactus) || block.is_shaped() || block.crop().is_some() {
                    let at = [world_x + x, y, world_z + z];
                    let around = (volume.block(x, y - 1, z), volume.block(x, y + 1, z));
                    let (sky, glow) = volume.light(x, y, z);
                    let light = (sky, glow.max(block.emission()));
                    shaped(&mut mesh.solid, at, block, around, light);
                    if !block.is_sea_life() {
                        continue;
                    }
                    // The water round it shows as any other.
                    block = Block::Water;
                }
                if block.is_plant() {
                    let at = [world_x + x, y, world_z + z];
                    let start = mesh.solid.indices.len();
                    plant(&mut mesh.solid, at, block, volume.light(x, y, z));
                    holes.extend(mesh.solid.indices.drain(start..));
                    continue;
                }
                let fluid = block.fluid().map(|(f, _)| f);

                for (face_index, face) in FACES.iter().enumerate() {
                    let [nx, ny, nz] = face.normal;
                    let neighbor = volume.block(x + nx, y + ny, z + nz);
                    let visible = match fluid {
                        None => !neighbor.is_opaque(),
                        Some(mine) => {
                            let same = neighbor.fluid().is_some_and(|(f, _)| f == mine);
                            // A fluid top stays visible under a ceiling, as
                            // its surface sits lower than the block above.
                            !same && (ny == 1 || !neighbor.is_opaque())
                        }
                    };
                    if !visible {
                        continue;
                    }

                    let (mut rgb, material) = block.appearance(ny);
                    let mut textured = 0;
                    if let Some(layer) = pack::layer(block, ny) {
                        rgb[0] = layer;
                        textured = TEXTURED;
                    }
                    let front = [x + nx, y + ny, z + nz];
                    let target = if block.is_water() { &mut mesh.water } else { &mut mesh.solid };
                    let base = target.vertices.len() as u32;
                    let mut brightness = [0u32; 4];

                    for (i, (cu, cv)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
                        let du = face.u.map(|c| c * (cu * 2 - 1));
                        let dv = face.v.map(|c| c * (cv * 2 - 1));
                        let (ao, sky, glow) = volume.corner(front, du, dv);
                        brightness[i] = ao as u32 * 5 + sky.max(glow) as u32;

                        let corner: [i32; 3] =
                            std::array::from_fn(|k| face.origin[k] + face.u[k] * cu + face.v[k] * cv);
                        let mut py = (y + corner[1]) as f32;
                        if let Some(fluid) = fluid
                            && corner[1] == 1
                        {
                            py = y as f32 + volume.surface(fluid, x, y, z, corner[0], corner[2]);
                        }
                        let glow = glow.max(block.emission());
                        target.vertices.push(Vertex {
                            position: [(world_x + x + corner[0]) as f32, py, (world_z + z + corner[2]) as f32],
                            color: [rgb[0], rgb[1], rgb[2], material],
                            light: [
                                ao,
                                sky,
                                face_index as u8 | textured | if material == MAT_LEAVES { SWAY } else { 0 },
                                glow,
                            ],
                        });
                    }

                    // Split along the brighter diagonal so shading stays even.
                    let order: [u32; 6] = if brightness[0] + brightness[2] >= brightness[1] + brightness[3] {
                        [0, 1, 2, 0, 2, 3]
                    } else {
                        [1, 2, 3, 1, 3, 0]
                    };
                    let indices = order.map(|i| base + i);
                    if matches!(material, MAT_LEAVES | MAT_GLASS) {
                        holes.extend(indices);
                    } else {
                        target.indices.extend(indices);
                    }
                }
            }
        }
    }
    mesh.solid.opaque = mesh.solid.indices.len() as u32;
    mesh.solid.indices.extend(holes);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn around(center: Chunk) -> Neighborhood {
        let mut n: Neighborhood = std::array::from_fn(|_| std::array::from_fn(|_| Arc::new(Chunk::empty())));
        n[1][1] = Arc::new(center);
        n
    }

    #[test]
    fn single_block_has_six_outward_faces() {
        let mut chunk = Chunk::empty();
        chunk.set(5, 5, 5, Block::Stone);
        let mesh = build(&around(chunk), 0, 0);
        assert_eq!(mesh.solid.vertices.len(), 24);
        assert_eq!(mesh.solid.indices.len(), 36);
        let center = Vec3::splat(5.5);
        for tri in mesh.solid.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(mesh.solid.vertices[tri[i] as usize].position));
            let normal = (b - a).cross(c - a);
            assert!(normal.dot((a + b + c) / 3.0 - center) > 0.0, "inward triangle");
        }
    }

    #[test]
    fn touching_blocks_share_no_faces() {
        let mut chunk = Chunk::empty();
        chunk.set(5, 5, 5, Block::Stone);
        chunk.set(6, 5, 5, Block::Dirt);
        assert_eq!(build(&around(chunk), 0, 0).solid.indices.len(), 10 * 6);
    }

    #[test]
    fn sealed_room_is_dark_and_open_ground_is_lit() {
        let mut chunk = Chunk::empty();
        for y in 0..40 {
            for z in 0..SIZE {
                for x in 0..SIZE {
                    chunk.set(x, y, z, Block::Stone);
                }
            }
        }
        chunk.set(8, 20, 8, Block::Air);
        // Surround with solid chunks so no light leaks in from the side.
        let solid = Arc::new(chunk);
        let n: Neighborhood = std::array::from_fn(|_| std::array::from_fn(|_| solid.clone()));
        let mesh = build(&n, 0, 0);
        for v in &mesh.solid.vertices {
            let expected = if v.position[1] == 40.0 { 15 } else { 0 };
            assert_eq!(v.light[1], expected, "{v:?}");
        }
    }
}
