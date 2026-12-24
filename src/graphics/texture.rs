//! The block textures, computed on the CPU for icons and held items. The
//! rules match the ones in `shader.wgsl`, so an icon looks like its block.

use crate::world::block::{
    Block, GRASS_TOP, MAT_BENCH, MAT_FURNACE, MAT_GLASS, MAT_GLOW, MAT_GRASS_SIDE, MAT_LAVA, MAT_LEAVES, MAT_ORE,
    MAT_PLANKS, MAT_SOIL, Tool,
};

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
        MAT_PLANKS if v % 3 == 2 || (u + v / 3 * 5).is_multiple_of(8) => color = scale(color, 0.68),
        MAT_BENCH if face_y == 1 && (u == 0 || u == 7 || v == 0 || v == 7 || u == 4 || v == 4) => {
            color = scale(color, 0.62)
        }
        MAT_BENCH if face_y == 0 && (u == 0 || u == 7 || v < 2) => color = scale(color, 1.2),
        MAT_BENCH if face_y == 0 && v > 3 => color = scale(color, 0.6),
        MAT_FURNACE if face_y == 0 && (2..=5).contains(&u) && (4..=6).contains(&v) => {
            color = if v == 6 { [250, 132, 30] } else { [24, 18, 18] };
        }
        MAT_SOIL if v.is_multiple_of(2) => color = scale(color, 0.7),
        // Icons cannot be see-through, so glass is a pale pane in a frame.
        MAT_GLASS if u == 0 || u == 7 || v == 0 || v == 7 || u + v == 4 => return [236, 246, 250],
        MAT_GLASS => return scale(color, 0.72),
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
        return goods(block, px, py).and_then(shaded);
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

/// Produce and other goods: true for the lit side, false for the shaded one,
/// None outside the shape.
fn goods(block: Block, px: usize, py: usize) -> Option<bool> {
    let (x, y) = (px as f32 - 7.5, py as f32 - 7.5);
    let round = |dx: f32, dy: f32, w: f32, h: f32| ((x - dx) / w).powi(2) + ((y - dy) / h).powi(2) <= 1.0;
    let inside = match block {
        // A little heap of grains.
        Block::Rice => round(0.0, -3.0, 6.0, 3.5) && !(px * 3 + py * 5).is_multiple_of(7),
        Block::Potato | Block::BakedPotato => round(0.0, 0.0, 6.0, 4.5),
        Block::Corn => round(0.0, 0.0, 3.2, 6.8) && !(px + py).is_multiple_of(4),
        Block::Pumpkin => round(-2.5, -0.5, 4.0, 5.0) || round(2.5, -0.5, 4.0, 5.0) || round(0.0, 5.0, 1.0, 2.0),
        Block::Cotton => round(-3.0, 0.0, 3.5, 3.5) || round(3.0, 0.0, 3.5, 3.5) || round(0.0, 3.0, 3.5, 3.5),
        Block::Mushroom => (round(0.0, 2.0, 6.5, 4.5) && y >= 1.0) || (x.abs() < 2.0 && (-6.0..1.0).contains(&y)),
        // Body and sleeves.
        _ => (x.abs() < 3.5 && (-6.0..6.0).contains(&y)) || (x.abs() < 6.5 && (1.0..6.0).contains(&y)),
    };
    inside.then_some(x < 1.0)
}

/// One pixel of a flat picture (a plant or an item), `py` counted from the ground; None is empty.
pub fn flat(block: Block, px: usize, py: usize) -> Option<[u8; 3]> {
    if block == Block::Torch {
        return torch(px, py);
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
        let (top, bottom) = (cube(Block::Grass, 0, 3, 0), cube(Block::Grass, 0, 3, 7));
        assert!(top[1] > top[0] && bottom[0] > bottom[1], "{top:?} {bottom:?}");
    }
}
