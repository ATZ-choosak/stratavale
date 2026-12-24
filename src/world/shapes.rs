//! Plants built out of small boxes: cactus and every crop.

use super::block::{Block, MAT_CACTUS, MAT_PLAIN, STAGES};
use super::crops::{Crop, Shape};
use crate::noise;

/// One box of a plant, inside its cell: (0, 0, 0) is the lower corner.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
    pub color: [u8; 3],
    pub material: u8,
    /// The top moves in the wind.
    pub sways: bool,
}

#[derive(Default)]
struct Build(Vec<Part>);

impl Build {
    /// A box from its middle on the ground plan, between two heights.
    fn add(&mut self, x: f32, z: f32, half: [f32; 2], y: [f32; 2], color: [u8; 3]) {
        self.0.push(Part {
            lo: [x - half[0], y[0], z - half[1]],
            hi: [x + half[0], y[1], z + half[1]],
            color,
            material: MAT_PLAIN,
            sways: false,
        });
    }

    fn swaying(&mut self) {
        if let Some(part) = self.0.last_mut() {
            part.sways = true;
        }
    }
}

const CACTUS: [u8; 3] = [92, 122, 70];

/// A ribbed column, with an arm on some middle lengths and a flower on some
/// tips. `seed` varies them from place to place.
pub fn cactus(below: bool, above: bool, seed: u64) -> Vec<Part> {
    let mut b = Build::default();
    let top = if above { 1.0 } else { 0.86 };
    b.add(0.5, 0.5, [0.27, 0.17], [0.0, top], CACTUS);
    b.add(0.5, 0.5, [0.17, 0.27], [0.0, top], CACTUS);
    b.add(0.5, 0.5, [0.21, 0.21], [0.0, top], CACTUS);
    if !above {
        b.add(0.5, 0.5, [0.17, 0.17], [top, 0.96], CACTUS);
        if seed.is_multiple_of(3) {
            b.add(0.56, 0.46, [0.09, 0.09], [0.96, 1.04], [202, 86, 104]);
            b.add(0.56, 0.46, [0.035, 0.035], [1.04, 1.08], [232, 190, 90]);
        }
    }
    if below && seed % 5 < 3 {
        let (dx, dz) = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)][(seed / 7 % 4) as usize];
        let at = |reach: f32| (0.5 + dx * reach, 0.5 + dz * reach);
        let low = 0.22 + (seed / 31 % 4) as f32 * 0.08;
        let (x, z) = at(0.38);
        b.add(x, z, [0.11 + dx.abs() * 0.04, 0.11 + dz.abs() * 0.04], [low, low + 0.2], CACTUS);
        let (x, z) = at(0.52);
        b.add(x, z, [0.115, 0.115], [low, low + 0.56], CACTUS);
        b.add(x, z, [0.07, 0.07], [low + 0.56, low + 0.62], CACTUS);
    }
    for part in &mut b.0 {
        part.material = if part.color == CACTUS { MAT_CACTUS } else { MAT_PLAIN };
    }
    b.0
}

/// A crop at `stage`, standing on the bed below its cell.
pub fn crop(crop: Crop, stage: u8, seed: u64) -> Vec<Part> {
    const LEAF: [u8; 3] = [86, 128, 60];
    const DARK: [u8; 3] = [62, 100, 50];
    const STEM: [u8; 3] = [112, 122, 66];
    const POLE: [u8; 3] = [128, 98, 66];
    let ripe = stage + 1 >= STAGES;
    let size = [0.35, 0.65, 1.0][stage.min(2) as usize];
    let fruit = crop.color();
    let mut b = Build::default();
    // A number from 0 to 1 that stays the same for one place in the bed.
    let r = |k: u32| ((seed >> (k % 48)) % 97) as f32 / 97.0;
    let spots = [(0.3, 0.3), (0.7, 0.34), (0.34, 0.7), (0.68, 0.68), (0.5, 0.48)];
    match crop.shape() {
        Shape::Grain => {
            for (i, &(x, z)) in spots.iter().enumerate() {
                let x = x + (r(i as u32 * 3) - 0.5) * 0.12;
                let h = size * (0.62 + 0.2 * r(i as u32 * 5 + 1));
                b.add(x, z, [0.014, 0.014], [0.0, h], if ripe { [172, 152, 86] } else { STEM });
                b.swaying();
                b.add(x + 0.06, z, [0.05, 0.012], [h * 0.5, h * 0.54], LEAF);
                if ripe {
                    b.add(x, z, [0.032, 0.032], [h - 0.04, h + 0.14], fruit);
                    b.swaying();
                }
            }
        }
        Shape::Cane => {
            for (i, &(x, z)) in [(0.36, 0.4), (0.66, 0.62)].iter().enumerate() {
                let h = size * (1.15 + 0.15 * r(i as u32 * 7));
                b.add(x, z, [0.028, 0.028], [0.0, h], STEM);
                b.swaying();
                for (k, side) in [-1.0f32, 1.0, -1.0].into_iter().enumerate() {
                    let y = h * (0.25 + 0.22 * k as f32);
                    b.add(x + side * 0.14, z, [0.13, 0.03], [y, y + 0.025], LEAF);
                    b.add(x, z + side * 0.13, [0.03, 0.12], [y + 0.08, y + 0.105], DARK);
                }
                if ripe {
                    b.add(x + 0.065, z, [0.042, 0.042], [h * 0.46, h * 0.46 + 0.2], fruit);
                    b.add(x, z, [0.045, 0.045], [h, h + 0.09], [204, 180, 112]);
                    b.swaying();
                }
            }
        }
        Shape::Bush => {
            b.add(0.5, 0.5, [0.025, 0.025], [0.0, size * 0.55], STEM);
            for (i, &(x, z)) in spots.iter().enumerate() {
                let (x, z) = (0.5 + (x - 0.5) * size, 0.5 + (z - 0.5) * size);
                let y = size * (0.22 + 0.34 * r(i as u32 * 4));
                let leaf = if i % 2 == 0 { LEAF } else { DARK };
                b.add(x, z, [0.13 * size, 0.13 * size], [y, y + 0.09 * size], leaf);
                if ripe {
                    let (w, h) = match crop {
                        Crop::Chili => (0.025, 0.14),
                        Crop::Eggplant => (0.055, 0.15),
                        Crop::Cotton => (0.075, 0.11),
                        _ => (0.06, 0.1),
                    };
                    let up = if crop == Crop::Cotton { y + 0.09 } else { y - h + 0.02 };
                    b.add(x + 0.07, z + 0.05, [w, w], [up, up + h], fruit);
                }
            }
        }
        Shape::Pods => {
            for (x, z) in [(0.34, 0.5), (0.66, 0.5)] {
                b.add(x, z, [0.022, 0.022], [0.0, 0.95], POLE);
                for k in 0..3 {
                    let y = size * (0.16 + 0.26 * k as f32);
                    let side = if k % 2 == 0 { 0.08 } else { -0.08 };
                    b.add(x + side, z, [0.09, 0.07], [y, y + 0.06], LEAF);
                    if ripe {
                        b.add(x - side * 0.8, z + 0.06, [0.016, 0.016], [y - 0.16, y + 0.08], fruit);
                    }
                }
            }
            b.add(0.5, 0.5, [0.19, 0.016], [0.9, 0.93], POLE);
        }
        Shape::Head => {
            let w = 0.34 * size;
            b.add(0.5, 0.5, [w, 0.09 * size], [0.02, 0.08], DARK);
            b.add(0.5, 0.5, [0.09 * size, w], [0.03, 0.09], DARK);
            b.add(0.5, 0.5, [w * 0.68, w * 0.68], [0.04, 0.16 * size], LEAF);
            if stage > 0 {
                b.add(0.5, 0.5, [w * 0.52, w * 0.52], [0.08, 0.36 * size], if ripe { fruit } else { LEAF });
                b.add(0.5, 0.5, [w * 0.3, w * 0.3], [0.36 * size, 0.41 * size], fruit);
            }
        }
        Shape::Root => {
            for (i, &(x, z)) in [(0.3, 0.32), (0.7, 0.4), (0.44, 0.72)].iter().enumerate() {
                if ripe {
                    b.add(x, z, [0.07, 0.07], [0.0, 0.1], fruit);
                }
                let tall = match crop {
                    Crop::Onion | Crop::Garlic => 0.5,
                    Crop::Potato => 0.3,
                    _ => 0.4,
                };
                let h = size * (tall + 0.1 * r(i as u32 * 9));
                for (dx, dz) in [(-0.045, 0.0), (0.045, 0.02), (0.0, -0.045)] {
                    let w = if crop == Crop::Potato { 0.05 } else { 0.014 };
                    b.add(x + dx, z + dz, [w, w], [if ripe { 0.08 } else { 0.0 }, h], LEAF);
                    b.swaying();
                }
            }
        }
        Shape::Gourd => {
            for (i, &(x, z)) in spots.iter().enumerate() {
                let (x, z) = (0.5 + (x - 0.5) * (0.5 + size), 0.5 + (z - 0.5) * (0.5 + size));
                let y = 0.03 + 0.05 * r(i as u32 * 6);
                b.add(x, z, [0.11 * (0.4 + size), 0.09 * (0.4 + size)], [y, y + 0.035], LEAF);
            }
            if ripe {
                let w = if crop == Crop::Watermelon { [0.26, 0.19] } else { [0.22, 0.22] };
                b.add(0.52, 0.5, w, [0.0, 0.32], fruit);
                for x in [0.4, 0.56, 0.7] {
                    b.add(x, 0.5, [0.025, w[1] + 0.008], [0.02, 0.325], fruit.map(|c| (c as u16 * 3 / 4) as u8));
                }
                b.add(0.52, 0.5, [0.03, 0.03], [0.32, 0.4], POLE);
            }
        }
        Shape::Ground => {
            for (i, &(x, z)) in spots.iter().enumerate() {
                let y = 0.04 + 0.12 * size * r(i as u32 * 6);
                b.add(x, z, [0.12 * size, 0.1 * size], [y, y + 0.05], if i % 2 == 0 { LEAF } else { DARK });
                if ripe && i != 4 {
                    b.add(x + 0.09, z + 0.07, [0.04, 0.04], [0.02, 0.12], fruit);
                }
            }
        }
        Shape::Clump => {
            for i in 0..14u32 {
                let x = 0.2 + 0.6 * r(i * 3);
                let z = 0.2 + 0.6 * r(i * 3 + 17);
                let h = size * (0.35 + 0.4 * r(i * 5 + 3));
                let color = if ripe && i % 2 == 0 { fruit } else { LEAF };
                b.add(x, z, [0.016, 0.016], [0.0, h], color);
                b.swaying();
                if crop == Crop::MorningGlory {
                    b.add(x, z, [0.055, 0.04], [h, h + 0.03], color);
                    b.swaying();
                }
            }
        }
        Shape::Tree => {
            let h = size * 1.3;
            b.add(0.5, 0.5, [0.06, 0.06], [0.0, h], if crop == Crop::Banana { STEM } else { POLE });
            for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let long = 0.24 * size;
                let half = [0.06 + f32::abs(dx) * long, 0.06 + f32::abs(dz) * long];
                b.add(0.5 + dx * long, 0.5 + dz * long, half, [h - 0.02, h + 0.015], LEAF);
                b.swaying();
                b.add(0.5 + dx * long * 1.9, 0.5 + dz * long * 1.9, [0.07, 0.07], [h - 0.1, h - 0.02], DARK);
                b.swaying();
            }
            if ripe {
                for (x, z) in [(0.61, 0.5), (0.4, 0.56), (0.5, 0.38)] {
                    b.add(x, z, [0.05, 0.05], [h - 0.26, h - 0.07], fruit);
                }
            }
        }
        Shape::Mushroom => {
            for (i, &(x, z)) in [(0.32, 0.36), (0.66, 0.56), (0.4, 0.72)].iter().enumerate() {
                let h = size * (0.18 + 0.12 * r(i as u32 * 8));
                b.add(x, z, [0.035, 0.035], [0.0, h], [222, 208, 184]);
                let w = 0.13 * size;
                b.add(x, z, [w, w], [h, h + 0.06 * size], fruit);
                b.add(x, z, [w * 0.6, w * 0.6], [h + 0.06 * size, h + 0.1 * size], fruit);
            }
        }
    }
    b.0
}

/// The parts of whatever box plant `block` is, if it is one.
pub fn parts(block: Block, below: Block, above: Block, at: [i32; 3]) -> Option<Vec<Part>> {
    let seed = noise::hash(0x91A7, at[0], at[1], at[2]);
    if block == Block::Cactus {
        return Some(cactus(below == Block::Cactus, above == Block::Cactus, seed));
    }
    block.crop().map(|(c, stage)| crop(c, stage, seed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plant_has_a_shape_that_grows() {
        for &c in Crop::ALL {
            let tallest = |stage| crop(c, stage, 12345).iter().map(|p| p.hi[1]).fold(0.0, f32::max);
            assert!(!crop(c, 0, 1).is_empty(), "{c:?}");
            assert!(tallest(2) >= tallest(0), "{c:?}");
            for part in crop(c, 2, 999) {
                assert!((0..3).all(|k| part.lo[k] < part.hi[k]), "{c:?} {part:?}");
                assert!(part.lo[1] >= -0.2 && part.hi[1] < 1.6, "{c:?} {part:?}");
            }
        }
    }
}
