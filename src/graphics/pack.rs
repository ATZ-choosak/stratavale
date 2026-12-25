//! The pictures of blocks and items. Each is a 16x16 PNG of its own under
//! `assets/textures`, loaded at start; whatever is missing is drawn by code,
//! and `--export-textures` writes those drawings out to be painted over.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::graphics::texture;
use crate::world::block::Block;

/// Pixels along one edge of every picture.
pub const SIZE: usize = 16;

/// A picture, rows from the top.
pub type Picture = Vec<[u8; 4]>;

/// The faces of cube blocks: file name, block and the y of the face's normal.
const FACES: [(&str, Block, i32); 81] = [
    ("bedrock", Block::Bedrock, 0),
    ("slate", Block::Slate, 0),
    ("stone", Block::Stone, 0),
    ("gravel", Block::Gravel, 0),
    ("dirt", Block::Dirt, 0),
    ("grass_top", Block::Grass, 1),
    ("grass_side", Block::Grass, 0),
    ("sand", Block::Sand, 0),
    ("sandstone", Block::Sandstone, 0),
    ("snow", Block::Snow, 0),
    ("wood_side", Block::Wood, 0),
    ("wood_top", Block::Wood, 1),
    ("leaves", Block::Leaves, 0),
    ("amber_leaves", Block::AmberLeaves, 0),
    ("pine_leaves", Block::PineLeaves, 0),
    ("cactus", Block::Cactus, 0),
    ("coal_ore", Block::CoalOre, 0),
    ("copper_ore", Block::CopperOre, 0),
    ("iron_ore", Block::IronOre, 0),
    ("lumen", Block::Lumen, 0),
    ("planks", Block::Planks, 0),
    ("workbench_top", Block::Workbench, 1),
    ("workbench_side", Block::Workbench, 0),
    ("furnace_side", Block::Furnace, 0),
    ("furnace_top", Block::Furnace, 1),
    ("anvil", Block::Anvil, 0),
    ("glass", Block::Glass, 0),
    ("farmland", Block::Farmland, 1),
    ("farmland_wet", Block::FarmWet, 1),
    ("farmland_compost", Block::FarmCompost, 1),
    ("farmland_compost_wet", Block::FarmCompostWet, 1),
    ("farmland_fish", Block::FarmRich, 1),
    ("farmland_fish_wet", Block::FarmRichWet, 1),
    ("bedrock_top", Block::Bedrock, 1),
    ("saltpetre_ore", Block::NiterOre, 0),
    ("assembly_top", Block::AssemblyBench, 1),
    ("assembly_side", Block::AssemblyBench, 0),
    ("chest_top", Block::Chest, 1),
    ("chest_side", Block::Chest, 0),
    ("build_lift", Block::BuildLift, 0),
    ("engine", Block::Engine, 0),
    ("drive_wheel", Block::DriveWheel, 0),
    ("propeller", Block::Propeller, 0),
    ("driver_seat", Block::DriverSeat, 0),
    ("job_board", Block::JobBoard, 0),
    ("passenger_seat", Block::PassengerSeat, 0),
    ("engine_copper", Block::EngineCopper, 0),
    ("engine_iron", Block::EngineIron, 0),
    ("pivot", Block::Pivot, 0),
    ("lift_post", Block::LiftPost, 0),
    ("door", Block::Door, 0),
    ("bed", Block::Bed, 0),
    ("brick_wall", Block::Brick, 0),
    ("stone_brick", Block::StoneBrick, 0),
    ("polished_slate", Block::PolishedSlate, 0),
    ("clay_roof_tile", Block::ClayTile, 0),
    ("blue_roof_tile", Block::SlateTile, 0),
    ("thatch", Block::Thatch, 0),
    ("white_plaster", Block::Plaster, 0),
    ("timber_frame", Block::TimberFrame, 0),
    ("cobblestone", Block::Cobble, 0),
    ("concrete", Block::Concrete, 0),
    ("corrugated_tin", Block::TinRoof, 0),
    ("steel_plate", Block::SteelPlate, 0),
    ("rusty_plate", Block::RustPlate, 0),
    ("canvas", Block::Canvas, 0),
    ("crate", Block::Crate, 0),
    ("barrel", Block::Barrel, 0),
    ("lantern", Block::Lantern, 0),
    ("paving_slab", Block::Paving, 0),
    ("solar_panel", Block::SolarPanel, 0),
    ("pipe_block", Block::Pipes, 0),
    ("dry_grass_top", Block::DryGrass, 1),
    ("dry_grass_side", Block::DryGrass, 0),
    ("red_sand", Block::RedSand, 0),
    ("coral_rock", Block::CoralRock, 0),
    ("tide_brick", Block::TideBrick, 0),
    ("tide_tile", Block::TideTile, 0),
    ("shell_column_side", Block::ShellColumn, 0),
    ("shell_column_top", Block::ShellColumn, 1),
    ("tide_lamp", Block::TideLamp, 0),
];

/// Plants drawn as crossed cards, which use their item picture in the world.
const CARDS: [Block; 4] = [Block::TallGrass, Block::RedFlower, Block::YellowFlower, Block::BlueFlower];

/// Which picture the world draws on a face of `block`, if it draws one. Water,
/// lava and the plants built of boxes are coloured by code.
pub fn layer(block: Block, face_y: i32) -> Option<u8> {
    if let Some(card) = CARDS.iter().position(|&b| b == block) {
        return Some((FACES.len() + card) as u8);
    }
    let block = block.base();
    let (block, face_y) = match block {
        _ if block.soil().is_some() => {
            if face_y == 1 {
                (block, 1)
            } else {
                (Block::Dirt, 0)
            }
        }
        Block::Grass if face_y < 0 => (Block::Dirt, 0),
        Block::Grass | Block::Workbench | Block::Furnace | Block::AssemblyBench | Block::Chest => {
            // The bench shows its side underneath; the furnace its top.
            let face = match (block, face_y) {
                (Block::Workbench | Block::AssemblyBench | Block::Chest, -1) => 0,
                (Block::Furnace, -1) => 1,
                _ => face_y,
            };
            (block, face)
        }
        Block::Wood | Block::ShellColumn => (block, face_y.abs()),
        Block::DryGrass => (block, (face_y == 1) as i32),
        Block::Bedrock => (block, (face_y == 1) as i32),
        _ => (block, 0),
    };
    let face_y = if matches!(
        block,
        Block::Grass
            | Block::Workbench
            | Block::Furnace
            | Block::Wood
            | Block::ShellColumn
            | Block::Bedrock
            | Block::DryGrass
            | Block::AssemblyBench
            | Block::Chest
    ) || block.soil().is_some()
    {
        face_y
    } else {
        0
    };
    FACES.iter().position(|&(_, b, y)| b == block && y == face_y).map(|i| i as u8)
}

pub struct Pack {
    /// The block faces in the order of `FACES`, then the cards.
    layers: Vec<Picture>,
    items: HashMap<u16, Picture>,
}

static PACK: OnceLock<Pack> = OnceLock::new();

/// The pictures in use: those loaded, or else the built-in ones.
pub fn get() -> &'static Pack {
    PACK.get_or_init(Pack::built_in)
}

/// Loads the pictures from `folder` over the built-in ones. Call before
/// anything is drawn; returns how many files were used.
pub fn load(folder: &Path) -> usize {
    let mut pack = Pack::built_in();
    let mut used = 0;
    let mut read = |path: PathBuf, into: &mut Picture| {
        if !path.is_file() {
            return;
        }
        match read_png(&path) {
            Ok(picture) => {
                *into = picture;
                used += 1;
            }
            Err(e) => eprintln!("{}: {e}; using the built-in picture", path.display()),
        }
    };
    for (i, (name, ..)) in FACES.iter().enumerate() {
        read(folder.join("blocks").join(format!("{name}.png")), &mut pack.layers[i]);
    }
    for block in item_blocks() {
        if let Some(picture) = pack.items.get_mut(&(block as u16)) {
            read(folder.join("items").join(format!("{}.png", file_name(block))), picture);
        }
    }
    for (i, block) in CARDS.iter().enumerate() {
        pack.layers[FACES.len() + i] = pack.items[&(*block as u16)].clone();
    }
    // Ignored if something was drawn already, which only tests could do.
    let _ = PACK.set(pack);
    used
}

/// Writes every built-in picture that has no file yet, so that drawings made
/// by hand are never overwritten. Returns how many were written.
pub fn export(folder: &Path) -> Result<usize, String> {
    let pack = Pack::built_in();
    let mut written = 0;
    let mut write = |dir: &str, name: &str, picture: &Picture| -> Result<(), String> {
        let dir = folder.join(dir);
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(format!("{name}.png"));
        if !path.exists() {
            write_png(&path, picture).map_err(|e| format!("{}: {e}", path.display()))?;
            written += 1;
        }
        Ok(())
    };
    for (i, (name, ..)) in FACES.iter().enumerate() {
        write("blocks", name, &pack.layers[i])?;
    }
    for block in item_blocks() {
        write("items", &file_name(block), &pack.items[&(block as u16)])?;
    }
    Ok(written)
}

/// `assets/textures` here or beside the program, however deep it was built.
pub fn find_folder() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok();
    let above = beside.iter().flat_map(|exe| exe.ancestors().skip(1));
    std::iter::once(Path::new(".")).chain(above).map(|dir| dir.join("assets").join("textures")).find(|dir| dir.is_dir())
}

/// What is drawn as a flat picture. Everything else has a model.
fn item_blocks() -> impl Iterator<Item = Block> {
    CARDS.into_iter()
}

fn file_name(block: Block) -> String {
    block.name().to_lowercase().replace(' ', "_")
}

impl Pack {
    fn built_in() -> Self {
        let square = |at: &dyn Fn(usize, usize) -> [u8; 4]| -> Picture {
            (0..SIZE * SIZE).map(|i| at(i % SIZE, i / SIZE)).collect()
        };
        let mut layers: Vec<Picture> =
            FACES.iter().map(|&(_, block, y)| square(&|x, row| texture::drawn_face(block, y, x, row))).collect();
        let items: HashMap<u16, Picture> = item_blocks()
            .map(|block| {
                let picture = square(&|x, row| {
                    let drawn = texture::drawn_item(block, x, SIZE - 1 - row);
                    drawn.map_or([0; 4], |[r, g, b]| [r, g, b, 255])
                });
                (block as u16, picture)
            })
            .collect();
        layers.extend(CARDS.iter().map(|&b| items[&(b as u16)].clone()));
        Self { layers, items }
    }

    /// One pixel of a block face, `row` counted from the top.
    pub fn face(&self, layer: u8, x: usize, row: usize) -> [u8; 4] {
        self.layers[layer as usize][row * SIZE + x]
    }

    /// One pixel of an item, `row` counted from the top.
    pub fn item(&self, block: Block, x: usize, row: usize) -> Option<[u8; 3]> {
        let [r, g, b, a] = self.items.get(&(block as u16))?[row * SIZE + x];
        (a >= 128).then_some([r, g, b])
    }

    pub fn layer_count(&self) -> u32 {
        self.layers.len() as u32
    }

    /// All layers at every size, largest first, four bytes a pixel.
    pub fn mips(&self) -> Vec<Vec<u8>> {
        let mut levels = vec![self.layers.iter().flatten().flatten().copied().collect::<Vec<u8>>()];
        let mut size = SIZE;
        while size > 1 {
            let above = &levels[levels.len() - 1];
            let half = size / 2;
            let mut next = Vec::with_capacity(self.layers.len() * half * half * 4);
            for layer in 0..self.layers.len() {
                for y in 0..half {
                    for x in 0..half {
                        let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                            let at = (layer * size * size + (2 * y + dy) * size + 2 * x + dx) * 4;
                            [above[at], above[at + 1], above[at + 2], above[at + 3]].map(u32::from)
                        });
                        let alpha: u32 = four.iter().map(|p| p[3]).sum();
                        // Clear pixels lend no colour to the smaller picture.
                        for c in 0..3 {
                            let weighed: u32 = four.iter().map(|p| p[c] * p[3]).sum();
                            next.push(weighed.checked_div(alpha).unwrap_or(four[0][c]) as u8);
                        }
                        next.push((alpha / 4) as u8);
                    }
                }
            }
            levels.push(next);
            size = half;
        }
        levels
    }
}

fn read_png(path: &Path) -> Result<Picture, String> {
    let file = BufReader::new(File::open(path).map_err(|e| e.to_string())?);
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let (width, height) = (reader.info().width as usize, reader.info().height as usize);
    if (width, height) != (SIZE, SIZE) {
        return Err(format!("is {width}x{height}, not {SIZE}x{SIZE}"));
    }
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("is too large")?];
    let info = reader.next_frame(&mut bytes).map_err(|e| e.to_string())?;
    let pixels = bytes[..info.buffer_size()].chunks_exact(info.color_type.samples());
    Ok(pixels
        .map(|p| match *p {
            [grey, a] => [grey, grey, grey, a],
            [r, g, b, a] => [r, g, b, a],
            _ => [0; 4],
        })
        .collect())
}

fn write_png(path: &Path, picture: &Picture) -> Result<(), String> {
    let file = File::create(path).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), SIZE as u32, SIZE as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let bytes: Vec<u8> = picture.iter().flatten().copied().collect();
    encoder.write_header().and_then(|mut w| w.write_image_data(&bytes)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cube_face_has_a_picture_and_names_are_unique() {
        for block in Block::ITEMS.into_iter().filter(|b| !b.is_flat() && !b.is_sea_life()) {
            for face_y in [-1, 0, 1] {
                assert!(layer(block, face_y).is_some(), "{block:?} {face_y}");
            }
        }
        assert_eq!(layer(Block::FarmWet, 0), layer(Block::Dirt, 0));
        assert_ne!(layer(Block::Grass, 1), layer(Block::Grass, 0));
        let mut names: Vec<String> = item_blocks().map(file_name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), item_blocks().count());
    }

    #[test]
    fn exported_pictures_read_back_and_drawn_ones_are_kept() {
        let folder = std::env::temp_dir().join(format!("stratavale-textures-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let count = export(&folder).unwrap();
        assert_eq!(count, FACES.len() + item_blocks().count());
        let stone = folder.join("blocks").join("stone.png");
        assert_eq!(read_png(&stone).unwrap(), Pack::built_in().layers[2]);
        write_png(&stone, &vec![[1, 2, 3, 255]; SIZE * SIZE]).unwrap();
        assert_eq!(export(&folder).unwrap(), 0);
        assert_eq!(read_png(&stone).unwrap()[0], [1, 2, 3, 255]);
        fs::remove_dir_all(&folder).unwrap();
    }
}
