//! GPU pipelines, chunk buffers, frustum culling and drawing. Each frame:
//! shadow map, sky and terrain, water, effects, hand, then the final image.

use crate::game::ripples::{GRID, Ripples};
use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Mat4, Vec3, Vec4};
use wgpu::util::DeviceExt;

use crate::game::sky::SkyState;
use crate::graphics::fx::FxVertex;
use crate::ui::UiVertex;
use crate::world::chunk::{ChunkPos, HEIGHT, SIZE};
use crate::world::mesher::{ChunkMesh, MeshData, Vertex};

mod gpu;
mod math;

pub use math::on_screen;

use gpu::*;
use math::*;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// (map size, half width covered, filter taps, filter radius in texels) for
/// each shadow quality; 0 is off and uses no map to speak of.
const SHADOWS: [(u32, f32, u32, f32); 5] =
    [(16, 72.0, 0, 0.0), (1024, 64.0, 8, 1.2), (2048, 72.0, 12, 1.8), (4096, 72.0, 20, 2.6), (4096, 48.0, 32, 3.2)];
/// Half the width of the area around the viewer that has shadows.
const HAND_FOV: f32 = 70.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    light_view_proj: [[f32; 4]; 4],
    camera: [f32; 4],
    light_dir: [f32; 4],
    sun_dir: [f32; 4],
    light_color: [f32; 4],
    ambient: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    fog: [f32; 4],
    /// x = snow cover, y = wind strength, z = shadow filter radius, w = taps.
    weather: [f32; 4],
    /// xyz = held torch, w = on.
    torch: [f32; 4],
    /// x = moon phase 0..1, y = season, 0 summer to 3 snow, z = sight under water.
    moon: [f32; 4],
    waves: [f32; 4],
}

/// Everything about the viewer needed to draw one frame.
#[derive(Clone, Copy)]
pub struct View {
    pub eye: Vec3,
    pub direction: Vec3,
    pub underwater: bool,
    /// How far one sees under water, and whether through a mask.
    pub sight: f32,
    pub masked: bool,
    pub headlamp: bool,
    pub time: f32,
    pub radius: i32,
    pub fov: f32,
    /// Shadow quality, 0 (off) to 4.
    pub shadows: i32,
    pub clouds: bool,
    /// Where a torch in the hand shines from.
    pub torch: Option<Vec3>,
    /// How much the sun shows on the lens, 0..1.
    pub flare: f32,
    /// Heat shimmer, 0..1.
    pub heat: f32,
}

pub struct Frame<'a> {
    pub view: View,
    pub sky: SkyState,
    pub outline: Option<IVec3>,
    /// Effects placed in the world.
    pub fx: &'a [FxVertex],
    /// Animals: solid shapes in the world.
    pub entities: &'a [FxVertex],
    /// The hand, in camera space.
    pub hand: &'a [FxVertex],
    pub ui: &'a [UiVertex],
    /// Moving water near the player.
    pub waves: Option<&'a Ripples>,
}

struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    /// The leading indices whose faces have no holes.
    opaque: u32,
}

/// The shadow map drawn last, and what it was drawn for.
#[derive(Clone, Copy)]
struct ShadowCache {
    matrix: Mat4,
    eye: Vec3,
    light: Vec3,
    /// Frames it has been used.
    age: u32,
}

/// Frames a shadow map is kept while nothing moves; leaves still sway in it.
const SHADOW_FRAMES: u32 = 4;

#[derive(Default)]
struct GpuChunk {
    solid: Option<GpuMesh>,
    water: Option<GpuMesh>,
}

/// Textures that follow the window size.
struct Targets {
    scene: wgpu::Texture,
    scene_view: wgpu::TextureView,
    scene_copy: wgpu::Texture,
    depth: wgpu::TextureView,
    water_group: wgpu::BindGroup,
    post_group: wgpu::BindGroup,
}

struct Layouts {
    water: wgpu::BindGroupLayout,
    post: wgpu::BindGroupLayout,
}

struct Pipelines {
    shadow: wgpu::RenderPipeline,
    shadow_solid: wgpu::RenderPipeline,
    cutout: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    water: wgpu::RenderPipeline,
    wave: wgpu::RenderPipeline,
    line: wgpu::RenderPipeline,
    fx: wgpu::RenderPipeline,
    hand: wgpu::RenderPipeline,
    post: wgpu::RenderPipeline,
    ui: wgpu::RenderPipeline,
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    globals: wgpu::Buffer,
    globals_group: wgpu::BindGroup,
    hand_globals: wgpu::Buffer,
    hand_group: wgpu::BindGroup,
    icon_group: wgpu::BindGroup,
    shadow_view: wgpu::TextureView,
    shadow_layout: wgpu::BindGroupLayout,
    compare_sampler: wgpu::Sampler,
    shadow_quality: i32,
    /// None when the map has to be drawn again.
    shadow_cache: Option<ShadowCache>,
    shadow_group: wgpu::BindGroup,
    post_uniform: wgpu::Buffer,
    waves: wgpu::Texture,
    wave_view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    layouts: Layouts,
    pipelines: Pipelines,
    targets: Targets,
    size: (u32, u32),
    chunks: HashMap<ChunkPos, GpuChunk>,
}

impl Renderer {
    /// Opens a graphics device, preferring the fast GPU. `surface` is None
    /// when rendering off screen.
    pub async fn request_device(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                ..Default::default()
            })
            .await
            .map_err(|e| format!("no compatible graphics adapter: {e}"))?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .map_err(|e| format!("could not open graphics device: {e}"))?;
        Ok((adapter, device, queue))
    }

    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat, width: u32, height: u32) -> Self {
        use wgpu::ShaderStages as Stage;
        let shader = device.create_shader_module(wgpu::include_wgsl!("../shader.wgsl"));
        let uniform_buffer = |size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries })
        };

        let globals_layout = layout(&[
            entry(0, Stage::VERTEX_FRAGMENT, UNIFORM),
            entry(
                1,
                Stage::FRAGMENT,
                wgpu::BindingType::Texture {
                    sample_type: FILTERED,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
            ),
            entry(2, Stage::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(3, Stage::FRAGMENT, sampled(FILTERED)),
        ]);
        let (tiles, tile_sampler) = block_tiles(&device, &queue);
        let skins = model_skins(&device, &queue);
        let shadow_layout = layout(&[
            entry(0, Stage::FRAGMENT, sampled(wgpu::TextureSampleType::Depth)),
            entry(1, Stage::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
        ]);
        let icon_layout = layout(&[
            entry(0, Stage::FRAGMENT, sampled(FILTERED)),
            entry(1, Stage::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ]);
        let layouts = Layouts {
            water: layout(&[
                entry(0, Stage::FRAGMENT, sampled(FILTERED)),
                entry(1, Stage::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(2, Stage::FRAGMENT, sampled(wgpu::TextureSampleType::Depth)),
                entry(3, Stage::VERTEX_FRAGMENT, sampled(wgpu::TextureSampleType::Float { filterable: false })),
            ]),
            post: layout(&[
                entry(0, Stage::FRAGMENT, sampled(FILTERED)),
                entry(1, Stage::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(2, Stage::FRAGMENT, UNIFORM),
            ]),
        };

        let globals = uniform_buffer(size_of::<Globals>());
        let hand_globals = uniform_buffer(size_of::<Globals>());
        let post_uniform = uniform_buffer(32);
        let with_tiles = |uniform: &wgpu::Buffer| {
            let resources = [
                uniform.as_entire_binding(),
                wgpu::BindingResource::TextureView(&tiles),
                wgpu::BindingResource::Sampler(&tile_sampler),
                wgpu::BindingResource::TextureView(&skins),
            ];
            group(&device, &globals_layout, &resources)
        };
        let globals_group = with_tiles(&globals);
        let hand_group = with_tiles(&hand_globals);

        let compare_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let (shadow_view, shadow_group) = shadow_target(&device, &shadow_layout, &compare_sampler, SHADOWS[3].0);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let icons = item_icons(&device, &queue);
        let icon_resources = [wgpu::BindingResource::TextureView(&icons), wgpu::BindingResource::Sampler(&sampler)];
        let icon_group = group(&device, &icon_layout, &icon_resources);

        let chunk_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint8x4, 2 => Uint8x4];
        let fx_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Float32x4];
        let ui_attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Unorm8x4, 2 => Float32x2];
        let line_attributes = wgpu::vertex_attr_array![0 => Float32x3];
        fn vertex(stride: usize, attributes: &[wgpu::VertexAttribute]) -> Option<wgpu::VertexBufferLayout<'_>> {
            Some(wgpu::VertexBufferLayout {
                array_stride: stride as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes,
            })
        }
        let chunk_buffer = || vertex(size_of::<Vertex>(), &chunk_attributes);
        let fx_buffer = || vertex(size_of::<FxVertex>(), &fx_attributes);

        use wgpu::CompareFunction::{Always, Less, LessEqual};
        let plain = || Recipe {
            vs: "vs_main",
            fs: None,
            layouts: &[],
            buffer: None,
            target: SCENE_FORMAT,
            blend: None,
            cull: None,
            depth: None,
            topology: wgpu::PrimitiveTopology::TriangleList,
            bias: Default::default(),
        };
        let alpha = Some(wgpu::BlendState::ALPHA_BLENDING);
        let pipelines = Pipelines {
            shadow: build(
                &device,
                &shader,
                Recipe {
                    vs: "vs_shadow",
                    fs: Some("fs_shadow"),
                    layouts: &[&globals_layout],
                    buffer: chunk_buffer(),
                    depth: Some((true, Less)),
                    bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.5, clamp: 0.0 },
                    ..plain()
                },
            ),
            shadow_solid: build(
                &device,
                &shader,
                Recipe {
                    vs: "vs_shadow",
                    layouts: &[&globals_layout],
                    buffer: chunk_buffer(),
                    depth: Some((true, Less)),
                    bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.5, clamp: 0.0 },
                    ..plain()
                },
            ),
            sky: build(
                &device,
                &shader,
                Recipe {
                    vs: "vs_screen",
                    fs: Some("fs_sky"),
                    layouts: &[&globals_layout],
                    depth: Some((false, Always)),
                    ..plain()
                },
            ),
            solid: build(
                &device,
                &shader,
                Recipe {
                    fs: Some("fs_solid"),
                    layouts: &[&globals_layout, &shadow_layout],
                    buffer: chunk_buffer(),
                    cull: Some(wgpu::Face::Back),
                    depth: Some((true, Less)),
                    ..plain()
                },
            ),
            cutout: build(
                &device,
                &shader,
                Recipe {
                    fs: Some("fs_main"),
                    layouts: &[&globals_layout, &shadow_layout],
                    buffer: chunk_buffer(),
                    cull: Some(wgpu::Face::Back),
                    depth: Some((true, Less)),
                    ..plain()
                },
            ),
            // Visible from below too, so not back-face culled.
            water: build(
                &device,
                &shader,
                Recipe {
                    fs: Some("fs_water"),
                    layouts: &[&globals_layout, &shadow_layout, &layouts.water],
                    buffer: chunk_buffer(),
                    depth: Some((false, Less)),
                    ..plain()
                },
            ),
            wave: build(
                &device,
                &shader,
                Recipe {
                    vs: "vs_wave",
                    fs: Some("fs_wave"),
                    layouts: &[&globals_layout, &shadow_layout, &layouts.water],
                    depth: Some((false, Less)),
                    ..plain()
                },
            ),
            line: build(
                &device,
                &shader,
                Recipe {
                    vs: "vs_line",
                    fs: Some("fs_line"),
                    layouts: &[&globals_layout],
                    buffer: vertex(12, &line_attributes),
                    blend: alpha,
                    depth: Some((false, LessEqual)),
                    topology: wgpu::PrimitiveTopology::LineList,
                    ..plain()
                },
            ),
            fx: build(
                &device,
                &shader,
                Recipe {
                    vs: "vs_fx",
                    fs: Some("fs_fx"),
                    layouts: &[&globals_layout],
                    buffer: fx_buffer(),
                    blend: alpha,
                    depth: Some((false, LessEqual)),
                    ..plain()
                },
            ),
            hand: build(
                &device,
                &shader,
                Recipe {
                    vs: "vs_fx",
                    fs: Some("fs_fx"),
                    layouts: &[&globals_layout],
                    buffer: fx_buffer(),
                    depth: Some((true, Less)),
                    ..plain()
                },
            ),
            post: build(
                &device,
                &shader,
                Recipe { vs: "vs_screen", fs: Some("fs_post"), layouts: &[&layouts.post], target: format, ..plain() },
            ),
            ui: build(
                &device,
                &shader,
                Recipe {
                    vs: "vs_ui",
                    fs: Some("fs_ui"),
                    layouts: &[&icon_layout],
                    buffer: vertex(size_of::<UiVertex>(), &ui_attributes),
                    target: format,
                    blend: alpha,
                    ..plain()
                },
            ),
        };
        let waves = texture(
            &device,
            GRID as u32,
            GRID as u32,
            wgpu::TextureFormat::Rgba32Float,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let wave_view = waves.create_view(&Default::default());
        let targets = create_targets(&device, &layouts, &sampler, &post_uniform, &wave_view, width, height);

        Self {
            device,
            queue,
            globals,
            globals_group,
            hand_globals,
            hand_group,
            icon_group,
            shadow_view,
            shadow_layout,
            compare_sampler,
            shadow_quality: 3,
            shadow_cache: None,
            shadow_group,
            post_uniform,
            waves,
            wave_view,
            sampler,
            layouts,
            pipelines,
            targets,
            size: (width, height),
            chunks: HashMap::new(),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.size = (width, height);
        self.targets = create_targets(
            &self.device,
            &self.layouts,
            &self.sampler,
            &self.post_uniform,
            &self.wave_view,
            width,
            height,
        );
    }

    /// Resizes the shadow map when the setting changes.
    pub fn set_shadow_quality(&mut self, quality: i32) {
        if quality != self.shadow_quality {
            self.shadow_quality = quality;
            self.shadow_cache = None;
            let size = SHADOWS[quality as usize].0;
            (self.shadow_view, self.shadow_group) =
                shadow_target(&self.device, &self.shadow_layout, &self.compare_sampler, size);
        }
    }

    pub fn set_chunk(&mut self, pos: ChunkPos, mesh: &ChunkMesh) {
        let chunk = GpuChunk { solid: upload(&self.device, &mesh.solid), water: upload(&self.device, &mesh.water) };
        self.chunks.insert(pos, chunk);
        self.shadow_cache = None;
    }

    pub fn remove_chunk(&mut self, pos: ChunkPos) {
        self.chunks.remove(&pos);
        self.shadow_cache = None;
    }

    /// Triangles in all the chunks that are loaded.
    pub fn triangles(&self) -> u64 {
        let meshes = self.chunks.values().flat_map(|c| [&c.solid, &c.water]);
        meshes.flatten().map(|m| u64::from(m.count) / 3).sum()
    }

    pub fn clear_chunks(&mut self) {
        self.chunks.clear();
        self.shadow_cache = None;
    }

    /// Chunks inside a view volume, nearest to `from` first.
    fn visible(&self, matrix: Mat4, from: Vec3) -> Vec<&GpuChunk> {
        let planes = frustum_planes(matrix);
        let mut found: Vec<(f32, &GpuChunk)> = self
            .chunks
            .iter()
            .filter_map(|(&(cx, cz), chunk)| {
                let min = Vec3::new((cx * SIZE) as f32, 0.0, (cz * SIZE) as f32);
                let max = min + Vec3::new(SIZE as f32, HEIGHT as f32, SIZE as f32);
                box_visible(&planes, min, max).then(|| (((min + max) * 0.5).distance_squared(from), chunk))
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found.into_iter().map(|(_, c)| c).collect()
    }

    /// The light's view of the world, and whether its map must be redrawn.
    fn shadow_view(&mut self, eye: Vec3, light: Vec3) -> (Mat4, bool) {
        // Close enough: a couple of blocks of walking, a quarter degree of sun.
        let usable =
            |c: &ShadowCache| c.age < SHADOW_FRAMES && c.eye.distance(eye) < 2.0 && c.light.dot(light) > 0.99999;
        if let Some(cache) = self.shadow_cache.as_mut().filter(|c| usable(c)) {
            cache.age += 1;
            return (cache.matrix, false);
        }
        let (size, spread, ..) = SHADOWS[self.shadow_quality as usize];
        let matrix = light_view_projection(eye, light, size, spread);
        self.shadow_cache = Some(ShadowCache { matrix, eye, light, age: 1 });
        (matrix, true)
    }

    fn write_globals(&self, frame: &Frame, light_view_proj: Mat4) -> Mat4 {
        let (view, sky) = (&frame.view, &frame.sky);
        let aspect = self.size.0 as f32 / self.size.1 as f32;
        let view_proj = view_projection(view, aspect);
        let (_, _, taps, radius) = SHADOWS[view.shadows as usize];
        let reach = (view.radius * SIZE) as f32 * (1.0 - sky.thickness);
        let flag = |on: bool| on as u32 as f32;
        let vec = |v: Vec3, w: f32| v.extend(w).to_array();

        let mut globals = Globals {
            view_proj: view_proj.to_cols_array_2d(),
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            light_view_proj: light_view_proj.to_cols_array_2d(),
            camera: vec(view.eye, view.time),
            light_dir: vec(sky.light_direction, flag(view.shadows > 0)),
            sun_dir: vec(sky.sun_direction, sky.daylight),
            light_color: vec(sky.light_color, sky.rain),
            ambient: vec(sky.ambient, flag(view.headlamp)),
            zenith: vec(sky.zenith, flag(view.underwater)),
            horizon: vec(sky.horizon, flag(view.clouds)),
            fog: [reach * 0.65, reach * 0.95, self.size.0 as f32, self.size.1 as f32],
            weather: [sky.snow_cover, sky.wind, radius, taps as f32],
            torch: view.torch.map_or([0.0; 4], |p| vec(p, 1.0)),
            moon: [sky.moon_phase, sky.season, view.sight, 0.0],
            waves: frame.waves.map_or([0.0; 4], |w| [w.origin.x, w.origin.y, w.level, 1.0]),
        };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        // The hand lives in camera space, so it needs only the lens.
        globals.view_proj = projection(HAND_FOV, aspect, 10.0).to_cols_array_2d();
        // No fog comes between it and the eye.
        globals.camera = vec(Vec3::ZERO, view.time);
        globals.zenith[3] = 0.0;
        (globals.fog[0], globals.fog[1]) = (1e6, 2e6);
        self.queue.write_buffer(&self.hand_globals, 0, bytemuck::bytes_of(&globals));
        // Where the sun falls on the screen, for the lens flare.
        let sun = view_proj * sky.sun_direction.extend(0.0);
        let ahead = sun.w > 0.0;
        let at = if ahead { [sun.x / sun.w * 0.5 + 0.5, 0.5 - sun.y / sun.w * 0.5] } else { [0.0; 2] };
        let flare = if ahead { view.flare } else { 0.0 };
        let wet = if view.underwater && view.masked { 2.0 } else { flag(view.underwater) };
        let post = [view.time, wet, view.heat, 0.0, at[0], at[1], flare, aspect];
        self.queue.write_buffer(&self.post_uniform, 0, bytemuck::cast_slice(&post));
        view_proj
    }

    fn write_waves(&self, waves: &Ripples) {
        let cells: Vec<[f32; 4]> = waves.cells().collect();
        let size = wgpu::Extent3d { width: GRID as u32, height: GRID as u32, depth_or_array_layers: 1 };
        let layout =
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(GRID as u32 * 16), rows_per_image: None };
        self.queue.write_texture(self.waves.as_image_copy(), bytemuck::cast_slice(&cells), layout, size);
    }

    /// Draws a frame into `target` and returns how many chunks were drawn.
    pub fn render(&mut self, target: &wgpu::TextureView, frame: &Frame) -> usize {
        let (light_view_proj, redraw_shadows) = self.shadow_view(frame.view.eye, frame.sky.light_direction);
        let view_proj = self.write_globals(frame, light_view_proj);
        if let Some(waves) = frame.waves {
            self.write_waves(waves);
        }
        let visible = self.visible(view_proj, frame.view.eye);

        let buffer = |contents: &[u8]| {
            (!contents.is_empty()).then(|| {
                self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents,
                    usage: wgpu::BufferUsages::VERTEX,
                })
            })
        };
        let outline = frame.outline.and_then(|c| buffer(bytemuck::cast_slice(&outline_edges(c))));
        let fx = buffer(bytemuck::cast_slice(frame.fx));
        let hand = buffer(bytemuck::cast_slice(frame.hand));
        let entities = buffer(bytemuck::cast_slice(frame.entities));
        let ui = buffer(bytemuck::cast_slice(frame.ui));

        fn attach(
            view: &wgpu::TextureView,
            load: wgpu::LoadOp<wgpu::Color>,
        ) -> [Option<wgpu::RenderPassColorAttachment<'_>>; 1] {
            [Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            })]
        }
        // `ops` of None makes the depth buffer read-only, so it can be sampled.
        fn depth(view: &wgpu::TextureView, write: bool) -> wgpu::RenderPassDepthStencilAttachment<'_> {
            wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: write
                    .then_some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }
        }
        fn begin<'a>(
            encoder: &'a mut wgpu::CommandEncoder,
            color: &[Option<wgpu::RenderPassColorAttachment>],
            depth: Option<wgpu::RenderPassDepthStencilAttachment>,
        ) -> wgpu::RenderPass<'a> {
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: color,
                depth_stencil_attachment: depth,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
        }
        fn draw_part(pass: &mut wgpu::RenderPass, mesh: &GpuMesh, part: std::ops::Range<u32>) {
            if part.is_empty() {
                return;
            }
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(part, 0, 0..1);
        }
        fn draw(pass: &mut wgpu::RenderPass, mesh: &GpuMesh) {
            draw_part(pass, mesh, 0..mesh.count);
        }

        let p = &self.pipelines;
        let t = &self.targets;
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let mut encoder = self.device.create_command_encoder(&Default::default());

        if frame.view.shadows > 0 && redraw_shadows {
            let mut pass = begin(&mut encoder, &[], Some(depth(&self.shadow_view, true)));
            pass.set_bind_group(0, &self.globals_group, &[]);
            let casters = self.visible(light_view_proj, frame.view.eye);
            pass.set_pipeline(&p.shadow_solid);
            for mesh in casters.iter().filter_map(|c| c.solid.as_ref()) {
                draw_part(&mut pass, mesh, 0..mesh.opaque);
            }
            pass.set_pipeline(&p.shadow);
            for mesh in casters.iter().filter_map(|c| c.solid.as_ref()) {
                draw_part(&mut pass, mesh, mesh.opaque..mesh.count);
            }
        }
        {
            let mut pass = begin(&mut encoder, &attach(&t.scene_view, clear), Some(depth(&t.depth, true)));
            pass.set_bind_group(0, &self.globals_group, &[]);
            pass.set_pipeline(&p.sky);
            pass.draw(0..3, 0..1);
            pass.set_bind_group(1, &self.shadow_group, &[]);
            pass.set_pipeline(&p.solid);
            for mesh in visible.iter().filter_map(|c| c.solid.as_ref()) {
                draw_part(&mut pass, mesh, 0..mesh.opaque);
            }
            pass.set_pipeline(&p.cutout);
            for mesh in visible.iter().filter_map(|c| c.solid.as_ref()) {
                draw_part(&mut pass, mesh, mesh.opaque..mesh.count);
            }
            if let Some(buffer) = &entities {
                pass.set_pipeline(&p.hand);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..frame.entities.len() as u32, 0..1);
            }
        }
        // Water reads what is behind it from a copy.
        encoder.copy_texture_to_texture(t.scene.as_image_copy(), t.scene_copy.as_image_copy(), t.scene.size());
        {
            let mut pass =
                begin(&mut encoder, &attach(&t.scene_view, wgpu::LoadOp::Load), Some(depth(&t.depth, false)));
            pass.set_bind_group(0, &self.globals_group, &[]);
            pass.set_pipeline(&p.water);
            pass.set_bind_group(1, &self.shadow_group, &[]);
            pass.set_bind_group(2, &t.water_group, &[]);
            // Back to front.
            for mesh in visible.iter().rev().filter_map(|c| c.water.as_ref()) {
                draw(&mut pass, mesh);
            }
            if frame.waves.is_some() {
                pass.set_pipeline(&p.wave);
                pass.draw(0..(GRID * GRID * 6) as u32, 0..1);
            }
            if let Some(buffer) = &outline {
                pass.set_pipeline(&p.line);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..24, 0..1);
            }
            if let Some(buffer) = &fx {
                pass.set_pipeline(&p.fx);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..frame.fx.len() as u32, 0..1);
            }
        }
        if let Some(buffer) = &hand {
            let mut pass = begin(&mut encoder, &attach(&t.scene_view, wgpu::LoadOp::Load), Some(depth(&t.depth, true)));
            pass.set_bind_group(0, &self.hand_group, &[]);
            pass.set_pipeline(&p.hand);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..frame.hand.len() as u32, 0..1);
        }
        {
            let mut pass = begin(&mut encoder, &attach(target, clear), None);
            pass.set_pipeline(&p.post);
            pass.set_bind_group(0, &t.post_group, &[]);
            pass.draw(0..3, 0..1);
            if let Some(buffer) = &ui {
                pass.set_pipeline(&p.ui);
                pass.set_bind_group(0, &self.icon_group, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..frame.ui.len() as u32, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
        visible.len()
    }
}
