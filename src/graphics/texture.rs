//! The block textures, computed on the CPU for icons and held items. The
//! rules match the ones in `shader.wgsl`, so an icon looks like its block.

use crate::graphics::pack;
use crate::world::block::{
    Block, GRASS_TOP, MAT_BARK, MAT_BENCH, MAT_CACTUS, MAT_DIRT, MAT_FURNACE, MAT_GLASS, MAT_GLOW, MAT_GRASS_SIDE,
    MAT_GRAVEL, MAT_LEAVES, MAT_ORE, MAT_PLANKS, MAT_RINGS, MAT_SAND, MAT_SANDSTONE, MAT_SLATE, MAT_SNOW, MAT_SOIL,
    MAT_STONE, MAT_TURF, Tool,
};
use crate::world::crops::{Crop, Shape};

/// Cells along one edge of a cube face in an icon.
pub const FACE_CELLS: usize = 8;
/// Cells along one edge of a cube held in the hand.
pub const HAND_CELLS: usize = 16;
/// Pixels along one edge of a plant picture.
pub const PLANT_CELLS: usize = 16;

fn hash3(x: i32, y: i32, z: i32) -> f32 {
    let qx = (x as u32).wrapping_mul(1597334673);
    let qy = (y as u32).wrapping_mul(3812015801);
    let qz = (z as u32).wrapping_mul(2798796415);
    let mut h = (qx ^ qy ^ qz).wrapping_mul(1597334673);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

fn scale(c: [u8; 3], f: f32) -> [u8; 3] {
    c.map(|v| (v as f32 * f).min(255.0) as u8)
}

/// Texels along one edge of a block's face.
pub const TEXELS: usize = 16;
/// Stands for the sides of the workbench among the materials.
const BENCH_SIDE: u8 = 25;

/// Smooth noise over a lattice `cell` texels wide, which repeats every block
/// so that neighbouring faces join up.
fn patchy(x: i32, y: i32, cell: i32, seed: i32) -> f32 {
    let period = TEXELS as i32 / cell;
    let (qx, qy) = (x as f32 / cell as f32, y as f32 / cell as f32);
    let (ix, iy) = (qx.floor() as i32, qy.floor() as i32);
    let ease = |f: f32| f * f * (3.0 - 2.0 * f);
    let (ux, uy) = (ease(qx - qx.floor()), ease(qy - qy.floor()));
    let at = |dx: i32, dy: i32| hash3((ix + dx).rem_euclid(period), (iy + dy).rem_euclid(period), seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * ux;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * ux;
    top + (bottom - top) * uy
}

/// Rounds a shade to steps of 0.07, so surfaces read as pixels, not as blur.
fn stepped(f: f32) -> f32 {
    (f / 0.07).round() * 0.07
}

/// Loose stones: how far a texel is from its nearest and second nearest stone
/// centre, which stone that is, and whether the texel is on its upper left.
fn pebble(x: i32, y: i32) -> (f32, i32, bool) {
    let size = TEXELS as i32;
    let mut best = (f32::MAX, 0, false);
    let mut next = f32::MAX;
    for i in 0..16 {
        let cx = (i % 4) * 4 + (hash3(i, 1, 13) * 3.0) as i32;
        let cy = (i / 4) * 4 + (hash3(i, 2, 13) * 3.0) as i32;
        // The shortest way round, so that stones carry over the edges.
        let dx = (x - cx + size / 2).rem_euclid(size) - size / 2;
        let dy = (y - cy + size / 2).rem_euclid(size) - size / 2;
        let d = (dx as f32).hypot(dy as f32);
        if d < best.0 {
            next = best.0;
            best = (d, i, dy - dx > 0);
        } else if d < next {
            next = d;
        }
    }
    (next - best.0, best.1, best.2)
}

/// Plates of bark: like `pebble`, but stretched up the trunk. How far a texel
/// is from a crack, which plate it is on, and whether that is its left side.
fn bark(x: i32, y: i32) -> (f32, i32, bool) {
    const PLATES: [(i32, i32); 9] = [(1, 2), (2, 11), (5, 6), (7, 14), (8, 1), (10, 9), (12, 4), (13, 13), (15, 8)];
    let size = TEXELS as i32;
    let mut best = (f32::MAX, 0, false);
    let mut next = f32::MAX;
    // The cracks wander a little on their way up.
    let x = x + (patchy(0, y, 4, 17) * 2.4) as i32 - 1;
    for (i, (cx, cy)) in PLATES.into_iter().enumerate() {
        let dx = (x - cx + size / 2).rem_euclid(size) - size / 2;
        let dy = (y - cy + size / 2).rem_euclid(size) - size / 2;
        let d = (dx as f32 * 1.9).hypot(dy as f32 * 0.6);
        if d < best.0 {
            next = best.0;
            best = (d, i as i32, dx < 0);
        } else if d < next {
            next = d;
        }
    }
    (next - best.0, best.1, best.2)
}

/// Where the lumps of ore sit, by their lower left corner.
const NUGGETS: [(i32, i32); 5] = [(2, 10), (9, 12), (6, 6), (12, 4), (2, 1)];

/// The texels of the short cracks in rock.
const CRACKS: [(i32, i32); 7] = [(2, 11), (3, 11), (4, 10), (10, 4), (11, 4), (12, 3), (13, 3)];

/// Which part of a lump of ore covers a texel, from 1 (shadow) to 3 (glint).
fn nugget(px: i32, py: i32) -> u8 {
    // Rows from the top.
    const LUMP: [[u8; 4]; 3] = [[0, 3, 2, 0], [3, 2, 2, 1], [0, 2, 1, 1]];
    for (x, y) in NUGGETS {
        let (dx, dy) = (px - x, py - y);
        if (0..4).contains(&dx) && (0..3).contains(&dy) && LUMP[2 - dy as usize][dx as usize] > 0 {
            return LUMP[2 - dy as usize][dx as usize];
        }
    }
    0
}

/// One texel of a surface, `px` across and `py` up the face: how light it is,
/// and how far it is the material's second colour.
fn tile(layer: u8, px: i32, py: i32) -> (f32, f32) {
    let fine = hash3(px, py, 7);
    let broad = patchy(px, py, 8, 1);
    let soft = stepped(0.9 + 0.12 * broad + 0.1 * fine);
    let flat = |f: f32| (soft * f, 0.0);
    let wrapped = |v: i32| v.rem_euclid(TEXELS as i32);
    match layer {
        // Turf hanging in a ragged fringe over earth, with its shadow below.
        MAT_GRASS_SIDE => {
            let edge = |x: i32| 16 - (3 + (hash3(x, 3, 1) * 3.0) as i32);
            if py >= edge(px) {
                let tip = if py == edge(px) { 0.82 } else { 1.0 };
                (stepped(0.9 + 0.22 * fine) * tip, 1.0)
            } else if py == edge(px) - 1 {
                (0.68, 0.0)
            } else {
                tile(MAT_DIRT, px, py)
            }
        }
        // Lumps of ore bedded in rock, each with a dark seat under it.
        MAT_ORE => match nugget(px, py) {
            0 if nugget(px, wrapped(py + 1)) > 0 => (soft * 0.68, 1.0),
            0 => (tile(MAT_STONE, px, py).0, 1.0),
            part => ([0.7, 1.0, 1.35][part as usize - 1], 0.0),
        },
        // Boards with seams, staggered joints, grain and nail heads.
        MAT_PLANKS => {
            let row = py / 4;
            let joint = (hash3(row, 3, 7) * 16.0) as i32;
            let tone = 0.9 + 0.16 * hash3(row, 5, 2);
            let grain = 0.93 + 0.13 * hash3(wrapped(px + row * 5) / 5, py, 4);
            if py % 4 == 0 || px == joint {
                (0.62, 0.0)
            } else if py % 4 == 2 && (px == wrapped(joint + 2) || px == wrapped(joint - 2)) {
                (0.7, 0.0)
            } else {
                (tone * grain * if py % 4 == 3 { 1.09 } else { 1.0 }, 0.0)
            }
        }
        MAT_BENCH => {
            let edge = !(2..=13).contains(&px);
            flat(if edge || !(2..=13).contains(&py) || px == 8 || py == 8 { 0.72 } else { 1.0 })
        }
        BENCH_SIDE => {
            let edge = !(2..=13).contains(&px);
            flat(if edge || py > 12 {
                1.16
            } else if py < 9 {
                0.6
            } else {
                1.0
            })
        }
        // Furrows with a lit crest.
        MAT_SOIL => flat([0.7, 0.82, 1.14, 0.98][py as usize % 4]),
        // Clods of earth, with pebbles that catch the light.
        MAT_DIRT => {
            let stone = |x: i32, y: i32| hash3(wrapped(x) / 2, wrapped(y), 2) > 0.91;
            if stone(px, py) {
                (if px % 2 == 0 { 1.12 } else { 0.95 }, 0.6)
            } else if stone(px, py + 1) {
                (0.7, 0.0)
            } else {
                (stepped(0.84 + 0.2 * patchy(px, py, 4, 6) + 0.16 * fine), 0.0)
            }
        }
        // Rock: broad blotches and short cracks, lit along their lower lips.
        MAT_STONE => {
            let crack = |x: i32, y: i32| CRACKS.contains(&(wrapped(x), wrapped(y)));
            let body = stepped(0.86 + 0.2 * patchy(px, py, 4, 5) + 0.08 * broad + 0.05 * fine);
            if crack(px, py) {
                (body * 0.84, 0.0)
            } else if crack(px, py + 1) {
                (body * 1.06, 0.0)
            } else {
                (body, 0.0)
            }
        }
        // Fine loose grain: soft mottling with no lines in it, a scatter of
        // darker and paler specks, and the odd small pebble.
        MAT_SAND => {
            let body = 0.955 + 0.05 * patchy(px, py, 4, 21) + 0.04 * fine;
            let pebble = |x: i32, y: i32| hash3(wrapped(x), wrapped(y), 31) > 0.975;
            let grain = hash3(px, py, 29);
            if pebble(px, py) {
                (1.07, 0.35)
            } else if pebble(px, py + 1) {
                (body * 0.9, 0.3)
            } else if grain > 0.9 {
                (body * 1.07, 0.0)
            } else if grain < 0.1 {
                (body * 0.98, 0.34)
            } else {
                (body, 0.0)
            }
        }
        // Rough bark: long uneven plates with deep cracks winding between
        // them, lit along one edge.
        MAT_BARK => {
            let (gap, plate, lit) = bark(px, py);
            let rough = hash3(px, py / 2, 8);
            if gap < 0.55 {
                (0.56 + 0.1 * rough, 0.0)
            } else {
                let body = 0.9 + 0.22 * hash3(plate, 4, 23) + 0.2 * (rough - 0.5);
                let edge = if gap < 1.3 { if lit { 1.2 } else { 0.82 } } else { 1.0 };
                // Short splits across a plate.
                let split = hash3(px / 3, py, 41) > 0.93;
                (body * edge * if split { 0.78 } else { 1.0 }, 0.0)
            }
        }
        MAT_SNOW => (0.96 + 0.04 * broad + if fine > 0.95 { 0.07 } else { 0.0 }, 0.0),
        // Rounded stones, lit from the upper left, with shadow between them.
        MAT_GRAVEL => {
            let (gap, stone, lit) = pebble(px, py);
            if gap < 0.8 {
                return (0.62, 0.0);
            }
            let body = 0.86 + 0.3 * hash3(stone, 3, 13);
            (body * if lit { 1.1 } else { 0.92 } * (0.96 + 0.08 * fine), 0.0)
        }
        // Thin layers and broader bands.
        MAT_SLATE => flat(0.88 + 0.26 * hash3((py + (broad * 3.0) as i32) % 16 / 2, 1, 1)),
        MAT_SANDSTONE => {
            let band = wrapped(py + (broad * 2.0) as i32);
            flat(if band % 4 == 0 { 0.84 } else { 0.96 + 0.13 * hash3(band / 4, 2, 1) })
        }
        // Ribs with pale spines along them.
        MAT_CACTUS if px % 4 == 3 && py % 4 == 1 => (1.0, 1.0),
        MAT_CACTUS => flat(0.82 + 0.1 * (px % 4) as f32),
        // Blades of grass, pale at the tip and dark at the root, a few dead.
        MAT_TURF => {
            let base = |y: i32| hash3(px, wrapped(y), 3) > 0.78;
            if base(py) {
                (0.8, 0.0)
            } else if base(py - 1) {
                (1.0, 0.0)
            } else if base(py - 2) {
                (1.18, if fine > 0.75 { 0.6 } else { 0.0 })
            } else {
                (stepped(0.89 + 0.14 * patchy(px, py, 4, 3) + 0.08 * fine), 0.0)
            }
        }
        // Growth rings on a sawn end, inside a rim of bark.
        MAT_RINGS => {
            let (dx, dy) = ((px as f32 - 7.5).abs(), (py as f32 - 7.5).abs());
            // Between a square and a circle.
            let d = (dx.max(dy) * 0.65 + dx.hypot(dy) * 0.35) as i32;
            if dx.max(dy) > 7.0 {
                (stepped(0.8 + 0.3 * fine), 1.0)
            } else {
                (if d % 2 == 1 { 0.82 } else { 1.04 } * (0.96 + 0.08 * fine), 0.0)
            }
        }
        _ => (soft, 0.0),
    }
}

/// A single leaf, rows from the top: how light each texel is, 0 for none.
const LEAF_STAMP: [&[u8; 5]; 4] = [b".33..", b"34321", b".2321", b"..11."];
/// A sprig of needles.
const NEEDLE_STAMP: [&[u8; 5]; 4] = [b"..4..", b".333.", b"32.23", b"1...1"];

/// Where the leaves of a canopy face sit, from the top left: those behind are
/// drawn darker, and whatever neither covers is open.
const BACK_LEAVES: [(usize, usize); 7] = [(2, 1), (10, 0), (14, 6), (6, 6), (0, 10), (10, 10), (5, 13)];
/// Pine needles are thin, so they need another layer to hang together.
const MORE_NEEDLES: [(usize, usize); 5] = [(4, 0), (12, 4), (1, 6), (8, 10), (13, 13)];
const FRONT_LEAVES: [(usize, usize); 9] =
    [(0, 0), (7, 2), (13, 1), (3, 5), (10, 6), (15, 10), (6, 9), (2, 12), (11, 13)];

/// How light one texel of a leafy face is, or None for a gap.
fn foliage(block: Block, x: usize, row: usize) -> Option<f32> {
    let stamp = if block == Block::PineLeaves { &NEEDLE_STAMP } else { &LEAF_STAMP };
    // Turned over for the amber tree, so the two do not look alike.
    let x = if block == Block::AmberLeaves { TEXELS - 1 - x } else { x };
    let part = |spots: &[(usize, usize)]| {
        spots.iter().rev().find_map(|&(left, top)| {
            let (dx, dy) = ((x + TEXELS - left) % TEXELS, (row + TEXELS - top) % TEXELS);
            let tone = *stamp.get(dy)?.get(dx)?;
            (tone != b'.').then(|| (tone - b'1') as usize)
        })
    };
    part(&FRONT_LEAVES).map(|tone| [0.82, 1.0, 1.18, 1.36][tone]).or_else(|| {
        let deep = || (block == Block::PineLeaves).then(|| part(&MORE_NEEDLES)).flatten();
        part(&BACK_LEAVES).or_else(deep).map(|tone| [0.52, 0.62, 0.72, 0.82][tone])
    })
}

/// The second colour of a material.
fn accent(material: u8) -> [u8; 3] {
    match material {
        MAT_GRASS_SIDE => GRASS_TOP,
        MAT_ORE => [120, 114, 106],
        MAT_DIRT => [143, 128, 107],
        MAT_CACTUS => [219, 209, 168],
        MAT_TURF => [168, 148, 87],
        MAT_RINGS => [94, 72, 54],
        MAT_SAND => [176, 142, 98],
        _ => [0; 3],
    }
}

fn surface(material: u8, px: i32, py: i32, side: bool, color: [u8; 3]) -> [u8; 3] {
    let layer = if material == MAT_BENCH && side { BENCH_SIDE } else { material };
    let (shade, mix) = tile(layer, px, py);
    let other = accent(material);
    let base = std::array::from_fn(|i| (color[i] as f32 * (1.0 - mix) + other[i] as f32 * mix) as u8);
    scale(base, shade)
}

/// The built-in picture of a block face, `row` counted from the top. Holes in
/// leaves and glass are left clear.
pub fn drawn_face(block: Block, face_y: i32, x: usize, row: usize) -> [u8; 4] {
    let block = block.base();
    let (color, material) = block.appearance(face_y);
    let (px, py) = (x as i32, (TEXELS - 1 - row) as i32);
    let side = face_y == 0;
    let solid = |[r, g, b]: [u8; 3]| [r, g, b, 255];
    if block == Block::Chest {
        return solid(chest(px, py, side, color));
    }
    if block == Block::JobBoard && side {
        // Slips of paper pinned to boards.
        let slip = |x0: i32, y0: i32, w: i32, h: i32| (x0..x0 + w).contains(&px) && (y0..y0 + h).contains(&py);
        if slip(2, 8, 5, 6) || slip(9, 7, 5, 5) || slip(4, 2, 7, 4) {
            let pin = (px, py) == (4, 13) || (px, py) == (11, 11) || (px, py) == (7, 5);
            let line = py % 2 == 0 && px % 7 != 2;
            return solid(if pin {
                [176, 56, 44]
            } else if line {
                [150, 136, 104]
            } else {
                [218, 204, 168]
            });
        }
    }
    if block.is_part() {
        return solid(part_face(block, px, py, color));
    }
    if let Some(painted) = building(block, px, py, side, color) {
        return solid(painted);
    }
    match material {
        MAT_GLOW => solid(scale(color, 0.95 + 0.2 * hash3(px / 2, py / 2, 3))),
        MAT_FURNACE if side && (4..=11).contains(&px) && (2..=7).contains(&py) => {
            solid(if py < 4 { [250, 132, 30] } else { [24, 18, 18] })
        }
        MAT_FURNACE => solid(surface(MAT_STONE, px, py, side, color)),
        // A frame and a glint.
        MAT_GLASS => {
            let frame = px == 0 || px == 15 || py == 0 || py == 15;
            let glint = px == py - 7 && px > 1;
            let [r, g, b] = if frame || glint { [220, 230, 232] } else { color };
            [r, g, b, if frame || glint { 255 } else { 0 }]
        }
        MAT_LEAVES => match foliage(block, x, row) {
            Some(light) => solid(scale(color, light)),
            // Gaps keep the leaf's colour, darkened, for the smaller copies.
            None => {
                let [r, g, b] = scale(color, 0.6);
                [r, g, b, 0]
            }
        },
        _ => solid(surface(material, px, py, side, color)),
    }
}

/// Planks in a dark frame with iron straps, and a brass catch on the sides.
fn chest(px: i32, py: i32, side: bool, color: [u8; 3]) -> [u8; 3] {
    let frame = px == 0 || px == 15 || py == 0 || py == 15 || (side && py == 10);
    if side && (6..=9).contains(&px) && (8..=12).contains(&py) {
        let hole = (px == 7 || px == 8) && py <= 10;
        return if hole { [50, 36, 22] } else { [212, 172, 80] };
    }
    if px == 3 || px == 12 {
        return [84, 86, 96];
    }
    if frame { scale(color, 0.55) } else { surface(MAT_PLANKS, px, py, side, color) }
}

/// The faces of the things that are only there to build with.
fn building(block: Block, px: i32, py: i32, side: bool, color: [u8; 3]) -> Option<[u8; 3]> {
    let speck = |by: f32| scale(color, 1.0 - by / 2.0 + by * hash3(px, py, block as i32));
    let edge = px == 0 || px == 15 || py == 0 || py == 15;
    // Courses of `tall` rows, each stone `wide` long, staggered.
    let courses = |tall: i32, wide: i32, mortar: [u8; 3]| {
        let row = py / tall;
        let along = px + row * wide / 2;
        if py % tall == 0 || along % wide == 0 {
            mortar
        } else {
            scale(color, 0.88 + 0.24 * hash3(along / wide, row, block as i32))
        }
    };
    Some(match block {
        Block::Brick => courses(4, 8, [196, 186, 170]),
        Block::StoneBrick => courses(8, 16, scale(color, 0.62)),
        Block::PolishedSlate if edge => scale(color, 0.72),
        Block::PolishedSlate => scale(color, 0.96 + 0.16 * (px + py) as f32 / 30.0),
        // Rows of tiles, rounded at the foot.
        Block::ClayTile | Block::SlateTile => {
            let along = (px + py / 5 * 2) % 4;
            let foot = py % 5 == 0;
            scale(
                color,
                if foot {
                    0.6
                } else if along == 0 {
                    0.78
                } else {
                    0.95 + 0.04 * (py % 5) as f32
                },
            )
        }
        Block::Thatch => {
            let straw = hash3(px, py / 6, 7);
            scale(color, if py % 6 == 0 { 0.66 } else { 0.8 + 0.4 * straw })
        }
        Block::Plaster => speck(0.1),
        Block::TimberFrame => {
            if edge || px == 1 || px == 14 || side && (px - py).abs() < 2 {
                [96, 68, 46]
            } else {
                speck(0.08)
            }
        }
        Block::Cobble => {
            let (cx, cy) = ((px + py / 5 * 2) / 5, py / 5);
            let gap = (px + py / 5 * 2) % 5 == 0 || py % 5 == 0;
            if gap { scale(color, 0.55) } else { scale(color, 0.82 + 0.36 * hash3(cx, cy, 3)) }
        }
        Block::Concrete if py == 0 || px == 0 => scale(color, 0.84),
        Block::Concrete => speck(0.14),
        Block::TinRoof => scale(color, [0.74, 0.9, 1.14, 0.96][px as usize % 4]),
        Block::SteelPlate | Block::RustPlate => {
            let rivet = matches!(px, 2 | 13) && matches!(py, 2 | 13);
            if rivet {
                [190, 196, 204]
            } else if edge {
                scale(color, 0.6)
            } else if block == Block::RustPlate && hash3(px / 3, py / 3, 9) > 0.55 {
                [180, 96, 48]
            } else {
                speck(0.1)
            }
        }
        Block::Canvas => scale(color, if (px + py) % 2 == 0 { 0.94 } else { 1.04 } - if px == 8 { 0.18 } else { 0.0 }),
        Block::Crate => {
            if edge || px == 1 || px == 14 || py == 1 || py == 14 || (px - py).abs() < 2 {
                scale(color, 0.62)
            } else {
                surface(MAT_PLANKS, px, py, side, color)
            }
        }
        Block::Barrel if side => {
            if matches!(py, 2 | 3 | 12 | 13) {
                [84, 86, 96]
            } else {
                scale(color, if px % 4 == 0 { 0.66 } else { 0.9 + 0.2 * hash3(px / 4, 0, 5) })
            }
        }
        Block::Barrel => {
            let d = (px as f32 - 7.5).hypot(py as f32 - 7.5);
            if d > 7.0 { [84, 86, 96] } else { scale(color, if d as i32 % 3 == 0 { 0.8 } else { 1.0 }) }
        }
        Block::Lantern if edge || px == 7 || px == 8 || py == 2 || py == 13 => [70, 58, 46],
        Block::Lantern => scale(color, 1.1 - ((px - 7).abs() + (py - 7).abs()) as f32 * 0.02),
        Block::Paving if px == 0 || py == 0 || px == 8 && py < 8 || py == 8 => scale(color, 0.72),
        Block::Paving => speck(0.12),
        Block::SolarPanel if edge => [168, 174, 184],
        Block::SolarPanel if px % 5 == 0 || py % 5 == 0 => [140, 160, 200],
        Block::SolarPanel => scale(color, 0.85 + (px + py) as f32 * 0.012),
        Block::Pipes => {
            let across = if side { py % 8 } else { px % 8 };
            let joint = if side { px == 4 || px == 5 } else { py == 4 || py == 5 };
            let shade = [0.45, 0.8, 1.1, 1.25, 1.1, 0.9, 0.7, 0.45][across as usize];
            scale(if joint { [120, 126, 138] } else { color }, shade)
        }
        _ => return None,
    })
}

/// A speckled egg in the colours of what comes out of it.
fn egg(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
    let (color, _) = block.appearance(0);
    let (x, y) = (px as f32 - 7.5, py as f32 - 7.0);
    // Narrower toward the top.
    let wide = 5.2 - y.max(0.0) * 0.22;
    let d = (x / wide).powi(2) + (y / 6.6).powi(2);
    if d > 1.0 {
        return None;
    }
    let shade = if d > 0.7 {
        0.7
    } else if x < -1.0 && y > 1.0 {
        1.2
    } else {
        1.0
    };
    let spot = hash3(px as i32 / 2, py as i32 / 2, block as i32) > 0.68;
    Some(scale(if spot { scale(color, 0.55) } else { color }, shade))
}

/// A hull with an engine hung off its stern.
fn motorboat(px: usize, py: usize) -> Option<[u8; 3]> {
    if (10..=12).contains(&py) && (1..=4).contains(&px) {
        return Some([104, 108, 120]);
    }
    if (2..10).contains(&py) && px == 2 {
        return Some([72, 74, 84]);
    }
    if (1..=3).contains(&py) && (1..=3).contains(&px) {
        return Some([196, 150, 80]);
    }
    let low = 4 + 3_usize.saturating_sub(py);
    if (4..=8).contains(&py) && px >= low.min(5) && px + 8 <= 15 + py.min(8) {
        return Some(if py == 8 { [170, 122, 78] } else { [132, 86, 52] });
    }
    None
}

/// The faces of the parts vehicles are built from.
fn part_face(block: Block, px: i32, py: i32, color: [u8; 3]) -> [u8; 3] {
    let frame = px == 0 || px == 15 || py == 0 || py == 15;
    let (dx, dy) = (px as f32 - 7.5, py as f32 - 7.5);
    let d = dx.hypot(dy);
    match block {
        Block::DriveWheel if d < 2.0 => [160, 164, 176],
        Block::DriveWheel if d < 5.0 => [150, 108, 68],
        Block::DriveWheel if d < 8.0 => color,
        Block::DriveWheel => scale(color, 0.6),
        Block::Propeller if d < 2.0 => [90, 92, 104],
        Block::Propeller if (dx.abs() < 2.0 || dy.abs() < 2.0) && d < 7.5 => color,
        Block::Propeller => [70, 82, 96],
        // Yellow and black warning stripes.
        Block::BuildLift if !(3..13).contains(&py) => {
            if (px + py) / 3 % 2 == 0 {
                color
            } else {
                [40, 36, 32]
            }
        }
        Block::BuildLift => {
            if (px - py).abs() < 2 || (px + py - 15).abs() < 2 {
                color
            } else {
                [72, 74, 84]
            }
        }
        Block::Engine if (4..12).contains(&py) && px % 3 == 0 && !frame => [46, 46, 54],
        Block::Engine if py >= 12 => [196, 150, 80],
        Block::DriverSeat | Block::PassengerSeat if py < 5 => [112, 78, 50],
        Block::Pivot if (d - 5.0).abs() < 1.0 || d < 2.0 => [206, 164, 84],
        Block::LiftPost if !(5..11).contains(&px) => [40, 36, 32],
        Block::Bed if py < 4 && px < 6 => [244, 240, 228],
        Block::Bed if py >= 11 => [118, 80, 50],
        Block::Door if frame || px == 8 || py == 9 => [96, 68, 44],
        Block::Door if (11..13).contains(&px) && (6..8).contains(&py) => [212, 172, 80],
        Block::EngineCopper | Block::EngineIron if (4..12).contains(&py) && px % 3 == 0 && !frame => [46, 46, 54],
        _ if frame => scale(color, 0.6),
        _ => color,
    }
}

/// Colour of one cell of a cube face, for icons and held blocks. `face_y` is
/// the y part of the normal; `u` runs rightwards and `v` downwards, both below
/// `cells`.
pub fn cube(block: Block, face_y: i32, u: usize, v: usize, cells: usize) -> [u8; 3] {
    // The pixel in the middle of the cell.
    let pixel = |i: usize| (i * TEXELS + TEXELS / 2) / cells;
    let Some(layer) = pack::layer(block, face_y) else {
        return block.appearance(face_y).0;
    };
    let [r, g, b, a] = pack::get().face(layer, pixel(u), pixel(v));
    // Icons cannot be see-through, so a gap is only darker.
    if a < 128 { scale(block.appearance(face_y).0, 0.6) } else { [r, g, b] }
}

/// One pixel of a flat picture (a plant or an item), `py` counted from the
/// ground; None is empty.
pub fn flat(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
    pack::get().item(block, px, TEXELS - 1 - py)
}
/// A pail with a handle, showing what it holds.
fn bucket(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
    let dx = px as f32 - 7.5;
    if (2..=10).contains(&py) {
        let half = 3.5 + ((py - 2) / 3) as f32;
        if dx.abs() > half {
            return None;
        }
        let content = match block {
            Block::WaterBucket => Some([64, 140, 230]),
            Block::LavaBucket => Some([250, 122, 28]),
            _ => Some([74, 82, 94]),
        };
        if (8..=9).contains(&py) && dx.abs() < half - 1.0 {
            return content;
        }
        let metal = if py == 10 {
            [226, 232, 240]
        } else if dx.abs() > half - 1.0 || py == 2 {
            [96, 104, 118]
        } else if dx < -1.0 {
            [196, 204, 214]
        } else {
            [156, 164, 178]
        };
        return Some(metal);
    }
    let above = py as f32 - 10.0;
    let reach = dx.hypot(above * 1.25);
    (above > 0.0 && (4.8..=6.2).contains(&reach)).then_some([120, 126, 138])
}

/// A stick with a flame on top.
fn torch(px: usize, py: usize) -> Option<[u8; 3]> {
    let dx = px as f32 - 7.5;
    if py < 9 {
        return (dx.abs() < 1.0).then_some(if dx < 0.0 { [164, 120, 76] } else { [126, 90, 56] });
    }
    let (half, color) = match py {
        9 => (1.5, [226, 96, 30]),
        10 | 11 => (2.5, [250, 150, 40]),
        12 => (1.5, [255, 200, 70]),
        13 => (1.0, [255, 236, 150]),
        _ => return None,
    };
    let core = dx.abs() < 1.0 && (10..=11).contains(&py);
    (dx.abs() <= half).then_some(if core { [255, 236, 150] } else { color })
}

/// Cuts of meat: a lump with fat round the edge and a bone, or a fish fillet.
fn meat(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
    let (color, _) = block.appearance(0);
    let (dx, dy) = (px as f32 - 7.5, py as f32 - 7.0);
    // Turned a little, so it does not look like a ball.
    let (x, y) = (dx * 0.87 + dy * 0.5, dy * 0.87 - dx * 0.5);
    let fish = block == Block::RawFish;
    let (wide, high) = if fish { (7.2, 3.6) } else { (6.4, 4.8) };
    let d = (x / wide).powi(2) + (y / high).powi(2);
    if d > 1.0 {
        return None;
    }
    if d > 0.68 {
        return Some(if fish { [150, 110, 110] } else { [244, 222, 200] });
    }
    if !fish && (x + 2.5).hypot(y) < 1.6 {
        return Some([252, 244, 228]);
    }
    if fish && ((x * 0.8 + y).rem_euclid(3.0)) < 0.7 {
        return Some([246, 206, 186]);
    }
    Some(scale(color, 0.85 + 0.3 * hash3(px as i32, py as i32, block as i32)))
}

/// Sticks, bars of metal, picks and axes. Handles stand upright in the middle
/// so they can be gripped.
fn gear(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
    const HANDLE: [u8; 3] = [146, 104, 64];
    const DARK: [u8; 3] = [108, 76, 48];
    let (head, _) = block.appearance(0);
    let handle = (px == 7 || px == 8).then_some(if px == 7 { HANDLE } else { DARK });
    if block == Block::Stick {
        return handle.filter(|_| (1..=13).contains(&py));
    }
    if matches!(block, Block::CopperIngot | Block::IronIngot) {
        // A bar, narrower on top.
        let inset = py.saturating_sub(5);
        let inside = (5..=9).contains(&py) && (2 + inset..=13 - inset).contains(&px);
        return inside.then(|| {
            scale(
                head,
                if py == 9 {
                    1.18
                } else if py == 5 {
                    0.7
                } else {
                    1.0
                },
            )
        });
    }
    let shaded = |light: bool| Some(scale(head, if light { 1.12 } else { 0.82 }));
    if block.is_goods() {
        return goods(block, px, py);
    }
    match block.tool()?.0 {
        Tool::Pick => {
            // A curved head across the top of the handle.
            let dx = (px as f32 - 7.5).abs();
            let top = 14.0 - dx * dx / 11.0;
            if dx < 7.0 && (py as f32) <= top && (py as f32) > top - 2.6 {
                return shaded((py as f32) > top - 1.3);
            }
        }
        Tool::Hoe => {
            // A flat blade bent over to one side.
            if (8..=12).contains(&px) && (12..=13).contains(&py) {
                return shaded(py == 13);
            }
            if (11..=12).contains(&px) && (9..=11).contains(&py) {
                return shaded(false);
            }
        }
        Tool::Can => return can(px, py).map(|light| scale(head, light)),
        Tool::Bow | Tool::Gun => return weapon_icon(block, px, py),
        Tool::Axe => {
            // A blade on one side, widening outward.
            if (8..=13).contains(&px) && py.abs_diff(11) <= 1 + (px - 8) / 2 {
                return shaded(px >= 12);
            }
            if (5..=6).contains(&px) && (10..=12).contains(&py) {
                return shaded(false);
            }
        }
    }
    handle.filter(|_| py <= 13)
}

/// The bow and musket, drawn by hand: rows from the top.
fn weapon_icon(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
    const MUSKET: [&str; 16] = [
        "..............s.",
        ".............mM.",
        "............mMw.",
        "...........bbw..",
        "..........mMw...",
        ".........mMw....",
        "........bbw.....",
        ".....k.mMw......",
        ".....kkMw.......",
        ".....mmmw.......",
        "....wWbtt.......",
        "...wWd.t........",
        "..wWWd..........",
        ".wWWd...........",
        "bWWd............",
        ".bd.............",
    ];
    const BOW: [&str; 16] = [
        "................",
        ".........wwwwd..",
        ".......wWWdddds.",
        "......wWd....s..",
        ".....wWd....s...",
        "....wWd....s....",
        "...wWd....s.....",
        "..gbg....s......",
        "..gGg...s.......",
        ".wbg...s........",
        ".wWd..s.........",
        ".wd..s..........",
        ".wd.s...........",
        ".wds............",
        "..s.............",
        "................",
    ];
    let gun = block == Block::Musket;
    let row = if gun { MUSKET[15 - py] } else { BOW[15 - py] };
    Some(match row.as_bytes()[px] {
        b'M' => [190, 196, 208],
        b'm' => [100, 106, 122],
        b'k' => [62, 64, 74],
        b'W' => [170, 118, 70],
        b'w' => [132, 88, 52],
        b'd' => [88, 58, 36],
        b'b' => [214, 172, 80],
        b't' => [150, 122, 70],
        b'g' => [70, 46, 34],
        b'G' => [104, 70, 48],
        // Brass bead on the gun, the string on the bow.
        b's' if gun => [240, 204, 100],
        b's' => [232, 224, 200],
        _ => return None,
    })
}

/// The wheel, cart and boat, drawn by hand: rows from the top.
fn vehicle_icon(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
    const WHEEL: [&str; 16] = [
        "................",
        ".....dWWWWd.....",
        "...dWWddddWWd...",
        "..dWd..w...dWd..",
        "..Wd.w.w..w.dW..",
        ".dW...www...dWd.",
        ".Wd....w.....dW.",
        ".WwwwwbbbwwwwwW.",
        ".Wd....bb....dW.",
        ".dW...www...dWd.",
        "..Wd.w.w.w..dW..",
        "..dWd..w...dWd..",
        "...dWWddddWWd...",
        ".....dWWWWd.....",
        "................",
        "................",
    ];
    const CART: [&str; 16] = [
        "................",
        "................",
        "................",
        ".WWWWWWWWWW.....",
        ".WdwwdwwdwW.....",
        ".WwwwwwwwwW.....",
        ".WdwwdwwdwWdd...",
        ".WWWWWWWWWW..dd.",
        ".ddddddddddd...d",
        "...dWWd.........",
        "..dWwwWd........",
        "..WwbbwW........",
        "..WwbbwW........",
        "..dWwwWd........",
        "...dWWd.........",
        "................",
    ];
    const BOAT: [&str; 16] = [
        "................",
        "................",
        "................",
        "..........W.....",
        ".........Wd.....",
        "........Wd......",
        ".WW....Wd....WW.",
        ".dWWWWWWWWWWWWd.",
        "..wwwwWdwwwwww..",
        "..dddWddddddddd.",
        "...wwwwwwwwww...",
        "....dddddddd....",
        "...wW...........",
        "................",
        "................",
        "................",
    ];
    let art = match block {
        Block::Cart => CART,
        Block::Boat => BOAT,
        _ => WHEEL,
    };
    Some(match art[15 - py].as_bytes()[px] {
        b'W' => [170, 118, 70],
        b'w' => [132, 88, 52],
        b'd' => [88, 58, 36],
        b'b' => [186, 192, 204],
        _ => return None,
    })
}

/// A watering can seen from the side: brightness, or None outside it.
fn can(px: usize, py: usize) -> Option<f32> {
    let (x, y) = (px as i32, py as i32);
    let body = (2..=9).contains(&x) && (2..=9).contains(&y);
    if body {
        return Some(if y == 9 || y == 2 {
            0.65
        } else if x < 5 {
            1.2
        } else {
            1.0
        });
    }
    let handle = (y == 13 && (3..=8).contains(&x)) || ((10..=12).contains(&y) && (x == 3 || x == 8));
    let spout = (10..=13).contains(&x) && y == x - 5;
    let rose = (13..=14).contains(&x) && (8..=11).contains(&y);
    (handle || spout || rose).then_some(if rose { 1.25 } else { 0.72 })
}

/// Produce and other goods: the colour of one pixel, None outside the shape.
fn goods(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
    const LEAF: [u8; 3] = [92, 130, 62];
    let (x, y) = (px as f32 - 7.5, py as f32 - 7.5);
    let round = |dx: f32, dy: f32, w: f32, h: f32| ((x - dx) / w).powi(2) + ((y - dy) / h).powi(2) <= 1.0;
    let (color, _) = block.appearance(0);
    // Lit from the left, with a little roughness.
    let body = |lit: bool| {
        let grain = 0.92 + 0.16 * hash3(px as i32, py as i32, block as i32);
        Some(scale(color, grain * if lit { 1.14 } else { 0.84 }))
    };
    let lit = x < 0.5;
    match block {
        // An open jaw at one end of a slanting shank, a ring at the other.
        Block::Wrench => {
            let (along, across) = ((x + y) * 0.707, (x - y) * 0.707);
            let shank = across.abs() < 1.4 && along.abs() < 6.0;
            let jaw = round(3.8, 3.8, 3.6, 3.6) && !(across.abs() < 1.3 && along > 4.6);
            let tail = round(-4.2, -4.2, 2.8, 2.8) && !round(-4.2, -4.2, 1.2, 1.2);
            (shank || jaw || tail).then(|| body(lit))?
        }
        // Sacks of feed, tied at the neck.
        Block::Compost | Block::FishMeal => {
            if (10.0..12.0).contains(&(y + 7.5)) && x.abs() < 3.0 {
                return Some([186, 164, 118]);
            }
            (round(0.0, -2.0, 5.5, 5.5) || (x.abs() < 2.5 && (3.0..7.0).contains(&y))).then(|| body(lit))?
        }
        // Body and sleeves.
        Block::Coat => ((x.abs() < 3.5 && (-6.0..6.0).contains(&y)) || (x.abs() < 6.5 && (1.0..6.0).contains(&y)))
            .then(|| body(lit))?,
        Block::BakedPotato => round(0.0, 0.0, 6.0, 4.5).then(|| body(lit))?,
        Block::WoodWheel | Block::Cart | Block::Boat => vehicle_icon(block, px, py),
        // A coil of cord.
        Block::Rope => {
            let ring = |dy: f32| round(0.0, dy, 6.0, 3.0) && !round(0.0, dy, 3.2, 1.2);
            (ring(-2.0) || ring(1.0)).then(|| body(!(px + py).is_multiple_of(3)))?
        }
        Block::Gunpowder => (y < 1.0 && x.abs() < (2.0 - y) * 0.85 && y > -5.0).then(|| body(lit))?,
        // Shaft, point and feathers.
        Block::Arrow => {
            if y > 3.0 {
                return (x.abs() < (7.5 - y) * 0.6).then_some([164, 166, 174]);
            }
            if y < -3.0 && x.abs() < 3.0 && x.abs() + y < -3.0 {
                return Some([228, 226, 214]);
            }
            (x.abs() < 0.9).then(|| body(lit))?
        }
        Block::Bullet => (round(-2.5, -2.0, 2.6, 2.6) || round(2.5, -1.0, 2.6, 2.6) || round(0.0, 2.5, 2.6, 2.6))
            .then(|| body(lit))?,
        // A skin stretched out, legs at the corners.
        Block::Hide => {
            let legs = x.abs() > 3.0 && y.abs() > 3.0 && x.abs() < 6.5 && y.abs() < 6.5;
            (round(0.0, 0.0, 4.8, 6.0) || legs).then(|| body(lit))?
        }
        Block::FurCoat => {
            let coat = (x.abs() < 3.5 && (-7.0..6.0).contains(&y)) || (x.abs() < 6.5 && (0.0..6.0).contains(&y));
            if coat && y > 3.0 && x.abs() < 3.5 {
                return Some([222, 206, 176]);
            }
            coat.then(|| body(lit))?
        }
        _ => {
            let crop = block.planting()?;
            let stalk = x.abs() < 1.0 && (3.0..7.5).contains(&y);
            match crop {
                Crop::Rice => {
                    (round(0.0, -3.0, 6.0, 3.5) && !(px * 3 + py * 5).is_multiple_of(7)).then(|| body(lit))?
                }
                Crop::Corn => {
                    if round(-3.0, -3.0, 1.6, 5.0) || round(3.0, -3.0, 1.6, 5.0) {
                        return Some(LEAF);
                    }
                    (round(0.0, 0.5, 3.0, 7.0) && !(px + py).is_multiple_of(4)).then(|| body(lit))?
                }
                Crop::Carrot => {
                    if y > 3.0 {
                        return (round(-2.0, 5.5, 1.2, 2.5) || round(1.0, 6.0, 1.2, 2.5)).then_some(LEAF);
                    }
                    (x.abs() < (y + 8.0) * 0.32).then(|| body(lit))?
                }
                Crop::Chili => {
                    if stalk {
                        return Some(LEAF);
                    }
                    round(x.signum() * 0.0 + (3.0 - y) * 0.22, -1.0, 2.0, 5.5).then(|| body(lit))?
                }
                Crop::Eggplant => {
                    if round(0.0, 4.0, 3.0, 2.0) || stalk {
                        return Some(LEAF);
                    }
                    (round(0.0, -2.0, 4.0, 5.0) || round(0.0, 1.0, 2.5, 3.0)).then(|| body(lit))?
                }
                Crop::LongBean | Crop::Lemongrass => {
                    let blade = [-4.0, 0.0, 4.0].iter().any(|&o| (x - o - y * 0.15).abs() < 1.0);
                    (blade && y.abs() < 7.0).then(|| body(lit))?
                }
                Crop::Banana => {
                    let bend = (x * x) / 14.0 - 2.0;
                    (x.abs() < 6.5 && y >= bend - 2.0 && y < bend + 1.8).then(|| body(y < bend))?
                }
                Crop::Onion | Crop::Garlic => {
                    if stalk {
                        return Some([184, 172, 120]);
                    }
                    (round(0.0, -2.0, 5.0, 4.5) || (x.abs() < 1.5 && (0.0..4.0).contains(&y)))
                        .then(|| body(lit && !px.is_multiple_of(3)))?
                }
                Crop::Strawberry => {
                    if round(0.0, 4.0, 4.0, 1.6) {
                        return Some(LEAF);
                    }
                    let seed = (px * 2 + py * 3).is_multiple_of(7);
                    (y < 4.0 && x.abs() < (y + 8.0) * 0.55)
                        .then(|| if seed { Some([232, 204, 120]) } else { body(lit) })?
                }
                Crop::Papaya => round(0.0, -1.0, 4.0, 6.5).then(|| body(lit))?,
                _ => match crop.shape() {
                    Shape::Gourd => {
                        if stalk {
                            return Some([116, 92, 60]);
                        }
                        (round(-2.5, -1.0, 4.2, 5.0) || round(2.5, -1.0, 4.2, 5.0)).then(|| body(px % 4 < 2))?
                    }
                    Shape::Head => round(0.0, 0.0, 6.0, 5.5).then(|| body((px + py * 2) % 5 < 2))?,
                    Shape::Mushroom => {
                        if x.abs() < 2.0 && (-6.0..1.0).contains(&y) {
                            return Some([222, 208, 184]);
                        }
                        (round(0.0, 2.0, 6.5, 4.5) && y >= 1.0).then(|| body(lit))?
                    }
                    Shape::Clump => {
                        let leaf = round(-3.0, 2.0, 2.5, 3.0) || round(3.0, 1.0, 2.5, 3.0) || round(0.0, 4.0, 2.5, 3.0);
                        if !leaf && x.abs() < 1.0 && y < 3.0 && y > -7.0 {
                            return Some([150, 160, 90]);
                        }
                        leaf.then(|| body(lit))?
                    }
                    Shape::Root => round(0.0, 0.0, 6.0, 4.5).then(|| body(lit))?,
                    Shape::Bush if crop == Crop::Cotton => {
                        (round(-3.0, 0.0, 3.5, 3.5) || round(3.0, 0.0, 3.5, 3.5) || round(0.0, 3.0, 3.5, 3.5))
                            .then(|| body(lit))?
                    }
                    _ => {
                        if round(0.0, 4.5, 3.0, 1.2) || stalk {
                            return Some(LEAF);
                        }
                        round(0.0, -1.0, 5.5, 5.0).then(|| body(lit))?
                    }
                },
            }
        }
    }
}
/// The built-in picture of a plant or an item, `py` counted from the ground.
pub fn drawn_item(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
    if block == Block::Torch {
        return torch(px, py);
    }
    if block.is_egg() {
        return egg(block, px, py);
    }
    if block == Block::Motorboat {
        return motorboat(px, py);
    }
    if block.tool().is_some() || block.is_material() || block.is_goods() {
        return gear(block, px, py);
    }
    if block.is_meat() {
        return meat(block, px, py);
    }
    if block.is_bucket() {
        return bucket(block, px, py);
    }
    let (color, _) = block.appearance(0);
    if block == Block::TallGrass {
        let blade = hash3(px as i32, 3, 8);
        let gap = hash3(px as i32, 5, 0) < 0.3;
        let height = 3 + (blade * 11.0) as usize;
        return (!gap && py < height).then(|| scale(color, 0.85 + 0.3 * hash3(px as i32, py as i32, 2)));
    }
    let (dx, dy) = (px as f32 - 7.5, py as f32 - 11.5);
    let d = dx * dx + dy * dy;
    if d <= 2.6 {
        let centre = if color[1] > 180 { [202, 112, 34] } else { [250, 222, 110] };
        return Some(centre);
    }
    if d <= 13.0 {
        return Some(color);
    }
    let stem = px == 7 && py < 10;
    let leaves = (py == 3 && (8..=10).contains(&px)) || (py == 5 && (4..=6).contains(&px));
    (stem || leaves).then_some([62, 132, 70])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plants_have_shapes_and_grass_blocks_a_turf_edge() {
        for block in [Block::TallGrass, Block::RedFlower, Block::YellowFlower, Block::BlueFlower] {
            let filled = (0..256).filter(|i| flat(block, i % 16, i / 16).is_some()).count();
            assert!((20..200).contains(&filled), "{block:?} {filled}");
        }
        let (top, bottom) = (cube(Block::Grass, 0, 3, 0, 8), cube(Block::Grass, 0, 3, 7, 8));
        assert!(top[1] > top[0] && bottom[0] > bottom[1], "{top:?} {bottom:?}");
    }
}
