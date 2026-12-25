//! A picture of every item, taken once from its model or its block faces, and
//! packed onto one sheet for the interface to show.

use std::sync::OnceLock;

use glam::{Vec2, Vec3};

use crate::graphics::{fx, model, texture};
use crate::world::block::Block;

/// Pixels along an icon, and icons along the sheet.
const SIDE: usize = 96;
const ACROSS: usize = 16;
/// Samples along each edge of a pixel.
const FINE: usize = 2;
const SAMPLES: usize = SIDE * FINE;

pub struct Sheet {
    pub width: u32,
    pub height: u32,
    /// Four bytes a pixel, colour already multiplied by the alpha.
    pub pixels: Vec<u8>,
}

/// The sheet with every icon on it.
pub fn sheet() -> &'static Sheet {
    static SHEET: OnceLock<Sheet> = OnceLock::new();
    SHEET.get_or_init(|| {
        let (width, height) = (ACROSS * SIDE, Block::ITEMS.len().div_ceil(ACROSS) * SIDE);
        let mut pixels = vec![0; width * height * 4];
        for (i, &block) in Block::ITEMS.iter().enumerate() {
            let (left, top) = (i % ACROSS * SIDE, i / ACROSS * SIDE);
            for (y, row) in take(block).as_chunks::<SIDE>().0.iter().enumerate() {
                let to = ((top + y) * width + left) * 4;
                pixels[to..to + SIDE * 4].copy_from_slice(row.as_flattened());
            }
        }
        Sheet { width: width as u32, height: height as u32, pixels }
    })
}

/// Where the icon of `block` lies: its corners on the sheet, 0..1.
pub fn place(block: Block) -> Option<(Vec2, Vec2)> {
    let base = block.base();
    let i = Block::ITEMS.iter().position(|&b| b == base)?;
    let size = Vec2::new((ACROSS * SIDE) as f32, (Block::ITEMS.len().div_ceil(ACROSS) * SIDE) as f32);
    let low = Vec2::new((i % ACROSS * SIDE) as f32, (i / ACROSS * SIDE) as f32);
    // Half a pixel in, so that neighbours do not show at the edge.
    Some(((low + 0.5) / size, (low + SIDE as f32 - 0.5) / size))
}

/// A flat piece to be drawn, its corners as (across, down, nearness).
struct Piece<'a> {
    corners: Vec<Vec3>,
    uv: Vec<Vec2>,
    shade: f32,
    color: Box<dyn Fn(Vec2) -> Option<[u8; 3]> + 'a>,
}

/// Seen from above one corner, as blocks have always been shown.
fn seen(p: Vec3) -> Vec3 {
    Vec3::new((p.x - p.z) * 0.5, (p.x + p.z) * 0.25 - p.y * 0.5, p.x + p.y + p.z)
}

fn pieces(block: Block) -> Vec<Piece<'static>> {
    let mut out: Vec<Piece> = Vec::new();
    if let Some(shape) = fx::shape_of(block) {
        let library = model::get();
        let show = fx::shown(block);
        for (part, at) in shape {
            for face in &part.faces {
                let corners: Vec<Vec3> = face.corners.iter().map(|&c| (show * at).transform_point3(c)).collect();
                let n = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero();
                if n.x + n.y + n.z <= 0.001 {
                    continue;
                }
                let size = n.abs();
                out.push(Piece {
                    corners: corners.into_iter().map(seen).collect(),
                    uv: face.uv.clone(),
                    shade: (size.x * 0.6 + size.y + size.z * 0.8) / (size.x + size.y + size.z),
                    color: Box::new(|uv| {
                        let (x, y) = (uv.x as usize, uv.y as usize);
                        let at = (y.min(library.height as usize - 1) * library.width as usize + x) * 4;
                        let [r, g, b, a] = *library.pixels.get(at..at + 4)? else { return None };
                        (a >= 128).then_some([r, g, b])
                    }),
                });
            }
        }
        return out;
    }
    let corners_uv = vec![Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
    if block.is_plant() {
        // Its picture, as it is drawn in the world.
        let n = texture::PLANT_CELLS;
        out.push(Piece {
            corners: vec![Vec3::ZERO, Vec3::X, Vec3::new(1.0, 1.0, 0.0), Vec3::Y],
            uv: corners_uv,
            shade: 1.0,
            color: Box::new(move |uv| {
                let cell = |t: f32| ((t * n as f32) as usize).min(n - 1);
                texture::flat(block, cell(uv.x), n - 1 - cell(uv.y))
            }),
        });
        return out;
    }
    // The top and the two sides that show: a corner, the step across and down.
    let sides = [
        (Vec3::Y, Vec3::X, Vec3::Z, 1, 1.0),
        (Vec3::new(0.0, 1.0, 1.0), Vec3::X, Vec3::NEG_Y, 0, 0.76),
        (Vec3::ONE, Vec3::NEG_Z, Vec3::NEG_Y, 0, 0.56),
    ];
    for (origin, across, down, face_y, shade) in sides {
        out.push(Piece {
            corners: [origin, origin + across, origin + across + down, origin + down].map(seen).to_vec(),
            uv: corners_uv.clone(),
            shade,
            color: Box::new(move |uv| {
                let cell = |t: f32| ((t * texture::TEXELS as f32) as usize).min(texture::TEXELS - 1);
                Some(texture::cube(block, face_y, cell(uv.x), cell(uv.y)))
            }),
        });
    }
    out
}

/// Draws one icon: rows of pixels from the top.
fn take(block: Block) -> Vec<[u8; 4]> {
    let mut pieces = pieces(block);
    // Fitted to the square with a hair of room round it.
    let points = || pieces.iter().flat_map(|p| &p.corners);
    let low = points().fold(Vec3::MAX, |a, &p| a.min(p));
    let high = points().fold(Vec3::MIN, |a, &p| a.max(p));
    let scale = SAMPLES as f32 * 0.97 / (high - low).truncate().max_element().max(0.01);
    let middle = ((low + high) / 2.0).truncate();
    for p in pieces.iter_mut().flat_map(|p| &mut p.corners) {
        let flat = (p.truncate() - middle) * scale + SAMPLES as f32 / 2.0;
        *p = flat.extend(p.z);
    }

    let mut near = vec![f32::MIN; SAMPLES * SAMPLES];
    let mut fine: Vec<Option<[u8; 3]>> = vec![None; SAMPLES * SAMPLES];
    for piece in &pieces {
        for i in 2..piece.corners.len() {
            let ids = [0, i - 1, i];
            let [a, b, c] = ids.map(|i| piece.corners[i]);
            let [ua, ub, uc] = ids.map(|i| piece.uv[i]);
            let area = (b - a).truncate().perp_dot((c - a).truncate());
            if area.abs() < 1e-4 {
                continue;
            }
            let (from, to) = (a.min(b).min(c).floor(), a.max(b).max(c).ceil());
            let span = |lo: f32, hi: f32| (lo.max(0.0) as usize)..(hi.max(0.0) as usize).min(SAMPLES);
            for y in span(from.y, to.y) {
                for x in span(from.x, to.x) {
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let v = (p - a.truncate()).perp_dot((c - a).truncate()) / area;
                    let w = (b - a).truncate().perp_dot(p - a.truncate()) / area;
                    if v < 0.0 || w < 0.0 || v + w > 1.0 {
                        continue;
                    }
                    let depth = a.z + (b.z - a.z) * v + (c.z - a.z) * w;
                    let at = y * SAMPLES + x;
                    if depth <= near[at] {
                        continue;
                    }
                    if let Some(color) = (piece.color)(ua + (ub - ua) * v + (uc - ua) * w) {
                        near[at] = depth;
                        fine[at] = Some(color.map(|c| (c as f32 * piece.shade) as u8));
                    }
                }
            }
        }
    }

    (0..SIDE * SIDE)
        .map(|i| {
            let (x, y) = (i % SIDE * FINE, i / SIDE * FINE);
            let mut sum = [0u32; 4];
            for at in (0..FINE * FINE).map(|k| (y + k / FINE) * SAMPLES + x + k % FINE) {
                if let Some([r, g, b]) = fine[at] {
                    for (total, c) in sum.iter_mut().zip([r, g, b, 255]) {
                        *total += u32::from(c);
                    }
                }
            }
            sum.map(|total| (total / (FINE * FINE) as u32) as u8)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_has_a_picture_of_its_own() {
        let covered = |block: Block| take(block).iter().filter(|p| p[3] > 0).count();
        for block in Block::ITEMS {
            let share = covered(block) as f32 / (SIDE * SIDE) as f32;
            assert!((0.05..=1.0).contains(&share), "{block:?} covers {share}");
            assert!(place(block).is_some());
        }
        // Items are pictures of models; only plants are drawn flat.
        for block in Block::ITEMS.into_iter().filter(|b| b.is_item()) {
            assert!(fx::shape_of(block).is_some_and(|s| !s.is_empty()), "{block:?} has no model");
        }
        assert_eq!(place(Block::Chest.turned(2)), place(Block::Chest));
    }
}
