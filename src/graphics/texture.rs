//! The built-in pictures of block faces and of the plants drawn as cards.

use crate::graphics::pack;
use crate::world::block::{
    Block, GRASS_TOP, MAT_BARK, MAT_BENCH, MAT_CACTUS, MAT_DIRT, MAT_FURNACE, MAT_GLASS, MAT_GLOW, MAT_GRASS_SIDE,
    MAT_GRAVEL, MAT_LEAVES, MAT_ORE, MAT_PLANKS, MAT_RINGS, MAT_SAND, MAT_SANDSTONE, MAT_SLATE, MAT_SNOW, MAT_SOIL,
    MAT_STONE, MAT_TURF,
};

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
        Block::CoralRock => {
            // Pores and lumps in a warm crust.
            let lumps = patchy(px, py, 4, 31);
            if hash3(px, py, 12) > 0.93 {
                scale(color, 0.55)
            } else if lumps > 0.62 && hash3(px / 2, py / 2, 8) > 0.5 {
                [240, 186, 120]
            } else {
                scale(color, 0.8 + 0.4 * lumps)
            }
        }
        Block::TideBrick => {
            let wall = courses(8, 8, scale(color, 0.62));
            // Weed creeps along the joints.
            if py % 8 == 1 && hash3(px, py, 4) > 0.55 { [66, 124, 92] } else { wall }
        }
        Block::TideTile => {
            // Overlapping scales.
            let row = py / 4;
            let (x, y) = ((px + row % 2 * 4) % 8, py % 4);
            let rim = (x - 4).abs() + 3 - y;
            let rim = rim == 4 || rim == 5 && y == 0;
            if rim { scale(color, 1.5) } else { scale(color, 0.8 + 0.1 * y as f32) }
        }
        Block::ShellColumn if side => {
            let flute = [0.7, 0.9, 1.05, 1.1][px as usize % 4];
            if !(2..=13).contains(&py) {
                scale([214, 178, 120], 1.0 - 0.15 * (py % 2) as f32)
            } else {
                scale(color, flute)
            }
        }
        Block::ShellColumn => {
            let (dx, dy) = (px as f32 - 7.5, py as f32 - 7.5);
            // The whorl of a shell.
            let turn = dy.atan2(dx) / std::f32::consts::TAU * 4.0 + dx.hypot(dy);
            scale(color, if turn.rem_euclid(4.0) < 1.2 { 0.76 } else { 1.0 })
        }
        Block::TideLamp if edge || px + py == 15 || px == py => [196, 160, 90],
        Block::TideLamp => scale(color, 1.12 - ((px - 7).abs() + (py - 7).abs()) as f32 * 0.02),
        Block::Pipes => {
            let across = if side { py % 8 } else { px % 8 };
            let joint = if side { px == 4 || px == 5 } else { py == 4 || py == 5 };
            let shade = [0.45, 0.8, 1.1, 1.25, 1.1, 0.9, 0.7, 0.45][across as usize];
            scale(if joint { [120, 126, 138] } else { color }, shade)
        }
        _ => return None,
    })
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

/// One pixel of a cube face, for icons. `face_y` is the y part of the normal;
/// `x` runs rightwards and `row` downwards.
pub fn cube(block: Block, face_y: i32, x: usize, row: usize) -> [u8; 3] {
    let Some(layer) = pack::layer(block, face_y) else {
        return block.appearance(face_y).0;
    };
    let [r, g, b, a] = pack::get().face(layer, x, row);
    // Icons are not see-through, so a gap is only darker.
    if a < 128 { scale(block.appearance(face_y).0, 0.6) } else { [r, g, b] }
}

/// One pixel of a flat picture of a plant, `py` counted from the
/// ground; None is empty.
pub fn flat(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
    pack::get().item(block, px, TEXELS - 1 - py)
}

/// The built-in picture of a flower or grass, `py` counted from the ground.
pub fn drawn_item(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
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
        let (top, bottom) = (cube(Block::Grass, 0, 7, 0), cube(Block::Grass, 0, 7, 15));
        assert!(top[1] > top[0] && bottom[0] > bottom[1], "{top:?} {bottom:?}");
    }
}
