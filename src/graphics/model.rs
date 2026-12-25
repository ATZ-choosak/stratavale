//! Models and their textures. Each is an OBJ file with a PNG of its own under
//! `assets/models`, loaded at start. Whatever has no file is built by code, and
//! `--export-models` writes those out to be reshaped and painted.
//!
//! A model is made of named parts (`o` lines in the OBJ). The game moves a
//! part by its name, so keep the names; anything else about it may change.
//! Parts whose name starts with `glow` give their own light, and world blocks
//! sway in the wind at the top of parts starting with `sway`.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use glam::{Mat4, Vec2, Vec3};

use crate::graphics::fx::{self, FxVertex};
use crate::graphics::models;
use crate::noise;

/// Texels to a block's length in the built-in textures.
const DENSITY: f32 = 32.0;
/// Width of a built-in model texture, and of the atlas they are packed into.
const SHEET: u32 = 256;
const ATLAS: u32 = 2048;

/// A flat polygon; corners run anticlockwise seen from outside.
#[derive(Clone, Debug)]
pub struct Face {
    pub corners: Vec<Vec3>,
    /// In texels of the model's picture, v running down.
    pub uv: Vec<Vec2>,
}

impl Face {
    pub fn normal(&self) -> Vec3 {
        let c = &self.corners;
        (c[1] - c[0]).cross(c[2] - c[0]).normalize_or(Vec3::Y)
    }

    /// The corners as triangles.
    pub fn triangles(&self) -> impl Iterator<Item = [usize; 3]> {
        (2..self.corners.len()).map(|i| [0, i - 1, i])
    }
}

#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub faces: Vec<Face>,
}

struct Picture {
    width: u32,
    height: u32,
    pixels: Vec<[u8; 4]>,
}

pub struct Model {
    pub parts: Vec<Part>,
    /// Where each moving part stands as the model was built.
    rest: HashMap<String, Mat4>,
}

impl Model {
    pub fn part(&self, name: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.name == name)
    }
}

/// How much brighter a face is for where it points.
pub fn shading(normal: Vec3) -> f32 {
    let n = normal * normal;
    n.x * if normal.x > 0.0 { 0.82 } else { 0.7 }
        + n.y * if normal.y > 0.0 { 1.0 } else { 0.55 }
        + n.z * if normal.z > 0.0 { 0.9 } else { 0.66 }
}

// ------------------------------------------------------------------ building

/// A model being built by code.
#[derive(Default)]
pub struct Baking {
    parts: Vec<Part>,
    rest: HashMap<String, Mat4>,
    current: String,
    /// The part of each face, in the order they were painted.
    order: Vec<String>,
    /// One painted rectangle for every face, in the order of the faces.
    patches: Vec<(u32, u32, Vec<[u8; 4]>)>,
}

enum Target<'a> {
    Bake(&'a mut Baking),
    Draw { model: &'a Model, out: &'a mut Vec<FxVertex>, light: Vec3 },
}

/// What a model is described to. The same description serves twice: once to
/// build the built-in model from boxes, and every frame to place its parts,
/// when the boxes are ignored and the loaded model is drawn instead.
pub struct Rig<'a> {
    target: Target<'a>,
}

/// Corners of a box numbered by bits (1 = +x, 2 = +y, 4 = +z), for each face
/// from its top left round anticlockwise as seen from outside.
const SIDES: [[usize; 4]; 6] = [[7, 5, 1, 3], [2, 0, 4, 6], [2, 6, 7, 3], [4, 0, 1, 5], [6, 4, 5, 7], [3, 1, 0, 2]];

impl Rig<'_> {
    /// What follows belongs to the part `name`, which stands at `at`.
    pub fn joint(&mut self, name: &str, at: Mat4) {
        match &mut self.target {
            Target::Bake(baking) => {
                baking.current = name.to_string();
                baking.rest.entry(name.to_string()).or_insert(at);
            }
            Target::Draw { model, out, light } => {
                let Some(part) = model.part(name) else { return };
                let rest = model.rest.get(name).copied().unwrap_or(Mat4::IDENTITY);
                emit(out, part, at * rest.inverse(), *light, |p| p);
            }
        }
    }

    /// More boxes for a part already placed. Placing it again would draw the
    /// whole of it a second time.
    pub fn resume(&mut self, name: &str) {
        if let Target::Bake(baking) = &mut self.target {
            baking.current = name.to_string();
        }
    }

    /// Places the part `name` with every point first moved by `bend`.
    pub fn bent(&mut self, name: &str, at: Mat4, bend: impl Fn(Vec3) -> Vec3) {
        match &mut self.target {
            Target::Bake(_) => self.joint(name, at),
            Target::Draw { model, out, light } => {
                if let Some(part) = model.part(name) {
                    emit(out, part, at, *light, bend);
                }
            }
        }
    }

    /// Whether boxes are being collected.
    pub fn baking(&self) -> bool {
        matches!(self.target, Target::Bake(_))
    }

    /// A box from -half to +half moved by `at`, coloured by `paint` at points
    /// measured from its centre. Ignored when drawing.
    pub fn cuboid(&mut self, at: Mat4, half: Vec3, paint: impl Fn(Vec3) -> [u8; 3]) {
        let Target::Bake(baking) = &mut self.target else { return };
        if baking.current.is_empty() {
            baking.current = "body".to_string();
        }
        let corner = |i: usize| {
            let sign = |bit: usize| if i & bit != 0 { 1.0 } else { -1.0 };
            half * Vec3::new(sign(1), sign(2), sign(4))
        };
        let seed = baking.patches.len() as i32;
        for side in SIDES {
            let [a, b, c, d] = side.map(corner);
            let texels = |edge: Vec3| ((edge.length() * DENSITY).ceil() as u32).clamp(2, 64);
            let (w, h) = (texels(d - a), texels(b - a));
            let mut pixels = Vec::with_capacity((w * h) as usize);
            for y in 0..h {
                for x in 0..w {
                    let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
                    let point = a.lerp(d, u).lerp(b.lerp(c, u), v);
                    let [r, g, b] = finish(paint(point), (x, y), (w, h), seed);
                    pixels.push([r, g, b, 255]);
                }
            }
            baking.patches.push((w, h, pixels));
            let (w, h) = (w as f32, h as f32);
            let face = Face {
                corners: [a, b, c, d].map(|p| at.transform_point3(p)).to_vec(),
                uv: vec![Vec2::ZERO, Vec2::new(0.0, h), Vec2::new(w, h), Vec2::new(w, 0.0)],
            };
            baking.order.push(baking.current.clone());
            match baking.parts.iter_mut().find(|p| p.name == baking.current) {
                Some(part) => part.faces.push(face),
                None => baking.parts.push(Part { name: baking.current.clone(), faces: vec![face] }),
            }
        }
    }

    /// A box of one colour at `centre` within `at`.
    pub fn boxed(&mut self, at: Mat4, centre: [f32; 3], half: [f32; 3], color: [u8; 3]) {
        self.cuboid(at * Mat4::from_translation(Vec3::from(centre)), Vec3::from(half), |_| color);
    }
}

/// Gives a flat colour the look of its material: grain in wood, a sheen on
/// metal, weave elsewhere, and a shaded rim.
fn finish(color: [u8; 3], (x, y): (u32, u32), (w, h): (u32, u32), seed: i32) -> [u8; 3] {
    let [r, g, b] = color.map(|c| c as i32);
    let random = |x: u32, y: u32| (noise::hash(0x51CE, x as i32, y as i32, seed) % 1000) as f32 / 1000.0;
    let wood = r > g + 14 && g > b + 8 && r < 200 && r - b < 110;
    let metal = (r - g).abs() < 14 && (b - g).abs() < 24 && (50..235).contains(&g);
    let mut f = 0.94 + 0.12 * random(x, y);
    if wood {
        // Streaks along the longer side.
        let (along, across) = if w >= h { (x, y) } else { (y, x) };
        f *= 0.9 + 0.2 * random(along / 5, across);
    } else if metal {
        let across = if w >= h { y as f32 / h as f32 } else { x as f32 / w as f32 };
        f *= if (0.2..0.45).contains(&across) { 1.14 } else { 0.97 };
    }
    if w >= 4 && h >= 4 && (x == 0 || y == 0 || x == w - 1 || y == h - 1) {
        f *= 0.86;
    }
    color.map(|c| (c as f32 * f).min(255.0) as u8)
}

/// Packs rectangles into shelves of the given width. Returns where each went
/// and the height used.
fn shelve(sizes: &[(u32, u32)], width: u32) -> (Vec<(u32, u32)>, u32) {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(sizes[i].1), i));
    let mut places = vec![(0, 0); sizes.len()];
    let (mut x, mut y, mut shelf) = (0, 0, 0);
    for i in order {
        let (w, h) = sizes[i];
        if x + w > width {
            (x, y, shelf) = (0, y + shelf, 0);
        }
        places[i] = (x, y);
        x += w;
        shelf = shelf.max(h);
    }
    (places, y + shelf)
}

/// Describes one model.
pub type Describe = Box<dyn Fn(&mut Rig)>;

fn bake(describe: &Describe) -> (Model, Picture) {
    let mut baking = Baking::default();
    describe(&mut Rig { target: Target::Bake(&mut baking) });
    // Patches were painted face by face, but parts may have been returned to.
    let sizes: Vec<(u32, u32)> = baking.patches.iter().map(|&(w, h, _)| (w, h)).collect();
    let (places, used) = shelve(&sizes, SHEET);
    let height = used.max(1).next_multiple_of(16);
    let mut picture = Picture { width: SHEET, height, pixels: vec![[0; 4]; (SHEET * height) as usize] };
    for ((w, h, pixels), &(px, py)) in baking.patches.iter().zip(&places) {
        for y in 0..*h {
            for x in 0..*w {
                picture.pixels[((py + y) * SHEET + px + x) as usize] = pixels[(y * w + x) as usize];
            }
        }
    }
    // Put each face on its patch.
    let mut next: HashMap<&str, usize> = HashMap::new();
    for (name, &(x, y)) in baking.order.iter().zip(&places) {
        let index = next.entry(name).or_default();
        if let Some(part) = baking.parts.iter_mut().find(|p| &p.name == name) {
            for uv in &mut part.faces[*index].uv {
                *uv += Vec2::new(x as f32, y as f32);
            }
        }
        *index += 1;
    }
    (Model { parts: baking.parts, rest: baking.rest }, picture)
}

// ------------------------------------------------------------------ drawing

fn emit(out: &mut Vec<FxVertex>, part: &Part, at: Mat4, light: Vec3, bend: impl Fn(Vec3) -> Vec3) {
    let light = if part.name.starts_with("glow") { Vec3::ONE } else { light };
    for face in &part.faces {
        let normal = face.normal();
        let color = fx::tint([255; 3], light * shading(normal), 255);
        for triangle in face.triangles() {
            for i in triangle {
                let position = at.transform_point3(bend(face.corners[i])).to_array();
                out.push(FxVertex { position, color, data: [face.uv[i].x, face.uv[i].y, fx::SKIN_KIND, 0.0] });
            }
        }
    }
}

/// Runs a description for what it returns, keeping none of its boxes.
pub fn unseen<T>(describe: impl FnOnce(&mut Rig) -> T) -> T {
    describe(&mut Rig { target: Target::Bake(&mut Baking::default()) })
}

/// Draws a model with its parts placed by `pose`.
pub fn draw(out: &mut Vec<FxVertex>, name: &str, light: Vec3, pose: impl FnOnce(&mut Rig)) {
    let Some(model) = get().models.get(name) else { return };
    pose(&mut Rig { target: Target::Draw { model, out, light } });
}

/// How many vertices a model has, all its parts together.
#[cfg(test)]
pub fn vertices(name: &str) -> usize {
    let parts = get().models.get(name).map_or(&[][..], |m| &m.parts);
    parts.iter().flat_map(|p| &p.faces).map(|f| f.triangles().count() * 3).sum()
}

/// Draws one part of a model, moved by `at` from where it was built.
pub fn draw_part(out: &mut Vec<FxVertex>, part: &Part, at: Mat4, light: Vec3) {
    emit(out, part, at, light, |p| p);
}

/// Draws the whole of a model that has no moving parts.
pub fn draw_at(out: &mut Vec<FxVertex>, name: &str, at: Mat4, light: Vec3) {
    let Some(model) = get().models.get(name) else { return };
    for part in &model.parts {
        emit(out, part, at, light, |p| p);
    }
}

// ------------------------------------------------------------------- library

pub struct Library {
    models: HashMap<String, Model>,
    /// Every picture side by side, for the graphics card.
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

static LIBRARY: OnceLock<Library> = OnceLock::new();

/// The models in use: those loaded, or else the built-in ones.
pub fn get() -> &'static Library {
    LIBRARY.get_or_init(|| Library::build(None).0)
}

pub fn model(name: &str) -> Option<&'static Model> {
    get().models.get(name)
}

/// Loads the models in `folder` over the built-in ones. Call before anything
/// is drawn; returns how many were read from files.
pub fn load(folder: &Path) -> usize {
    let (library, used) = Library::build(Some(folder));
    // Ignored if something was drawn already, which only tests could do.
    let _ = LIBRARY.set(library);
    used
}

/// `assets/models` here or beside the program, however deep it was built.
pub fn find_folder() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok();
    let above = beside.iter().flat_map(|exe| exe.ancestors().skip(1));
    std::iter::once(Path::new(".")).chain(above).map(|dir| dir.join("assets").join("models")).find(|dir| dir.is_dir())
}

/// Writes every built-in model that has no file yet, so that work done by hand
/// is never overwritten. Returns how many were written.
pub fn export(folder: &Path) -> Result<usize, String> {
    let mut written = 0;
    for (name, describe) in models::all() {
        let path = folder.join(format!("{name}.obj"));
        if path.exists() {
            continue;
        }
        let (model, picture) = bake(&describe);
        let dir = path.parent().unwrap_or(folder);
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        write(&path, &model, &picture).map_err(|e| format!("{}: {e}", path.display()))?;
        written += 1;
    }
    Ok(written)
}

fn write(path: &Path, model: &Model, picture: &Picture) -> std::io::Result<()> {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("model");
    let mut text = format!("# Stratavale model. Keep the names of the objects.\nmtllib {stem}.mtl\n");
    let (mut positions, mut uvs) = (0, 0);
    for part in &model.parts {
        text += &format!("o {}\nusemtl {stem}\n", part.name);
        // Faces share corners, so the shape holds together when edited.
        let mut seen: HashMap<[u32; 3], usize> = HashMap::new();
        for face in &part.faces {
            let mut line = String::from("f");
            for (corner, uv) in face.corners.iter().zip(&face.uv) {
                let key = corner.to_array().map(|v| v.to_bits());
                let index = *seen.entry(key).or_insert_with(|| {
                    text += &format!("v {} {} {}\n", corner.x, corner.y, corner.z);
                    positions += 1;
                    positions
                });
                text += &format!("vt {} {}\n", uv.x / picture.width as f32, 1.0 - uv.y / picture.height as f32);
                uvs += 1;
                line += &format!(" {index}/{uvs}");
            }
            text += &line;
            text.push('\n');
        }
    }
    fs::write(path, text)?;
    fs::write(path.with_extension("mtl"), format!("newmtl {stem}\nKd 1 1 1\nmap_Kd {stem}.png\n"))?;

    let file = BufWriter::new(File::create(path.with_extension("png"))?);
    let mut png = png::Encoder::new(file, picture.width, picture.height);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let pixels = picture.pixels.as_flattened();
    png.write_header().and_then(|mut w| w.write_image_data(pixels)).map_err(std::io::Error::other)
}

fn read_picture(path: &Path) -> Result<Picture, String> {
    let file = BufReader::new(File::open(path).map_err(|e| e.to_string())?);
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buffer = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let info = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
    if info.width > ATLAS || info.height > ATLAS {
        return Err(format!("larger than {ATLAS} pixels"));
    }
    let step = info.color_type.samples();
    let pixels = buffer[..info.buffer_size()]
        .chunks_exact(step)
        .map(|p| match step {
            1 => [p[0], p[0], p[0], 255],
            2 => [p[0], p[0], p[0], p[1]],
            3 => [p[0], p[1], p[2], 255],
            _ => [p[0], p[1], p[2], p[3]],
        })
        .collect();
    Ok(Picture { width: info.width, height: info.height, pixels })
}

/// The parts of an OBJ file whose pictures are `width` by `height`.
fn parse(text: &str, width: f32, height: f32) -> Result<Vec<Part>, String> {
    let (mut positions, mut uvs) = (Vec::new(), Vec::new());
    let mut parts: Vec<Part> = Vec::new();
    let mut name = "body".to_string();
    for (number, line) in text.lines().enumerate() {
        let bad = || format!("line {}: cannot be read", number + 1);
        let mut words = line.split_whitespace();
        let Some(kind) = words.next() else { continue };
        match kind {
            "v" | "vt" => {
                let n: Vec<f32> = words.filter_map(|w| w.parse().ok()).collect();
                if kind == "v" && n.len() >= 3 {
                    positions.push(Vec3::new(n[0], n[1], n[2]));
                } else if kind == "vt" && n.len() >= 2 {
                    uvs.push(Vec2::new(n[0] * width, (1.0 - n[1]) * height));
                } else {
                    return Err(bad());
                }
            }
            "o" | "g" => name = words.next().unwrap_or("body").to_string(),
            "f" => {
                // `v`, `v/vt` or `v/vt/vn`, counting from 1 or back from the end.
                let pick = |text: Option<&str>, len: usize| {
                    let i: i64 = text.filter(|t| !t.is_empty())?.parse().ok()?;
                    let i = if i < 0 { len as i64 + i } else { i - 1 };
                    usize::try_from(i).ok().filter(|&i| i < len)
                };
                let mut face = Face { corners: Vec::new(), uv: Vec::new() };
                for word in words {
                    let mut ids = word.split('/');
                    let corner = pick(ids.next(), positions.len()).ok_or_else(bad)?;
                    face.corners.push(positions[corner]);
                    face.uv.push(pick(ids.next(), uvs.len()).map_or(Vec2::ZERO, |i| uvs[i]));
                }
                if face.corners.len() < 3 {
                    return Err(bad());
                }
                match parts.iter_mut().find(|p| p.name == name) {
                    Some(part) => part.faces.push(face),
                    None => parts.push(Part { name: name.clone(), faces: vec![face] }),
                }
            }
            _ => {}
        }
    }
    Ok(parts)
}

impl Library {
    fn build(folder: Option<&Path>) -> (Self, usize) {
        let mut used = 0;
        let mut made: Vec<(String, Model, Picture)> = models::all()
            .into_iter()
            .map(|(name, describe)| {
                let (mut model, mut picture) = bake(&describe);
                if let Some(path) = folder.map(|f| f.join(format!("{name}.obj"))).filter(|p| p.is_file()) {
                    let read = read_picture(&path.with_extension("png")).and_then(|picture| {
                        let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                        Ok((parse(&text, picture.width as f32, picture.height as f32)?, picture))
                    });
                    match read {
                        Ok((parts, drawn)) => {
                            (model.parts, picture) = (parts, drawn);
                            used += 1;
                        }
                        Err(e) => eprintln!("{}: {e}; using the built-in model", path.display()),
                    }
                }
                (name, model, picture)
            })
            .collect();

        // A clear texel between pictures keeps them from bleeding together.
        let sizes: Vec<(u32, u32)> = made.iter().map(|(_, _, p)| (p.width + 1, p.height + 1)).collect();
        let (places, used_height) = shelve(&sizes, ATLAS + 1);
        let (width, height) = (ATLAS, used_height.next_multiple_of(16));
        let mut pixels = vec![0; (width * height * 4) as usize];
        for ((_, model, picture), &(px, py)) in made.iter_mut().zip(&places) {
            for y in 0..picture.height {
                let from = (y * picture.width) as usize;
                let row = picture.pixels[from..from + picture.width as usize].as_flattened();
                let to = (((py + y) * width + px) * 4) as usize;
                pixels[to..to + row.len()].copy_from_slice(row);
            }
            for uv in model.parts.iter_mut().flat_map(|p| &mut p.faces).flat_map(|f| &mut f.uv) {
                *uv += Vec2::new(px as f32, py as f32);
            }
        }
        let models = made.into_iter().map(|(name, model, _)| (name, model)).collect();
        (Self { models, width, height, pixels }, used)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_models_fit_the_atlas_and_survive_a_round_trip() {
        let library = get();
        assert!(library.height <= 4095, "atlas is {} tall", library.height);
        let dir = std::env::temp_dir().join(format!("stratavale-models-{}", std::process::id()));
        let written = export(&dir).unwrap();
        assert_eq!(written, models::all().len());
        assert_eq!(export(&dir).unwrap(), 0, "files are never overwritten");
        let (loaded, used) = Library::build(Some(&dir));
        assert_eq!(used, written);
        for (name, model) in &library.models {
            let faces = |m: &Model| m.parts.iter().map(|p| (p.name.clone(), p.faces.len())).collect::<Vec<_>>();
            assert_eq!(faces(model), faces(&loaded.models[name]), "{name}");
        }
        let _ = fs::remove_dir_all(dir);
    }
}
