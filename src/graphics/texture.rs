//! The block textures, computed on the CPU for icons and held items. The
//! rules match the ones in `shader.wgsl`, so an icon looks like its block.

use crate::world::block::{Block, GRASS_TOP, MAT_GLOW, MAT_GRASS_SIDE, MAT_LAVA, MAT_LEAVES, MAT_ORE};

/// Cells along one edge of a cube face in an icon.
pub const FACE_CELLS: usize = 8;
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

/// Colour of one cell of a cube face. `face_y` is the y part of the normal;
/// `u` runs rightwards and `v` downwards, both below `FACE_CELLS`.
pub fn cube(block: Block, face_y: i32, u: usize, v: usize) -> [u8; 3] {
    let (mut color, material) = block.appearance(face_y);
    let (x, y, seed) = (u as i32, v as i32, block as i32 * 7 + face_y);
    let grain = hash3(x, y, seed);
    match material {
        MAT_GRASS_SIDE if v < 2 + (hash3(x, 9, seed) > 0.5) as usize => color = GRASS_TOP,
        MAT_ORE if hash3(x / 2, y / 2, seed + 31) < 0.6 => color = [116, 114, 118],
        // Gaps between the leaves show as dark patches.
        MAT_LEAVES if hash3(x, y, seed + 11) < 0.3 => return scale(color, 0.42),
        MAT_LAVA => {
            let heat = hash3(x / 2, y / 2, seed + 5);
            color = if heat < 0.3 {
                [120, 30, 14]
            } else if heat < 0.7 {
                [240, 100, 20]
            } else {
                [255, 196, 70]
            };
        }
        MAT_GLOW => return scale(color, 0.95 + 0.2 * grain),
        _ => {}
    }
    scale(color, 0.86 + 0.26 * grain)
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

/// One pixel of a flat picture (a plant or an item), `py` counted from the ground; None is empty.
pub fn flat(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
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
        let (top, bottom) = (cube(Block::Grass, 0, 3, 0), cube(Block::Grass, 0, 3, 7));
        assert!(top[1] > top[0] && bottom[0] > bottom[1], "{top:?} {bottom:?}");
    }
}
