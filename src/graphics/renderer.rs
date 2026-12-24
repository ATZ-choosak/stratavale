//! GPU pipelines, chunk buffers, frustum culling and drawing. Each frame:
//! shadow map, sky and terrain, water, effects, hand, then the final image.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Mat4, Vec3, Vec4};
use wgpu::util::DeviceExt;

use crate::game::sky::SkyState;
use crate::graphics::fx::FxVertex;
use crate::ui::UiVertex;
use crate::world::chunk::{ChunkPos, HEIGHT, SIZE};
use crate::world::mesher::{ChunkMesh, MeshData, Vertex};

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
    /// x = moon phase 0..1.
    moon: [f32; 4],
}

/// Everything about the viewer needed to draw one frame.
#[derive(Clone, Copy)]
pub struct View {
    pub eye: Vec3,
    pub direction: Vec3,
    pub underwater: bool,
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
}

struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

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
    sky: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    water: wgpu::RenderPipeline,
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
    shadow_view: wgpu::TextureView,
    shadow_layout: wgpu::BindGroupLayout,
    compare_sampler: wgpu::Sampler,
    shadow_quality: i32,
    shadow_group: wgpu::BindGroup,
    post_uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    layouts: Layouts,
    pipelines: Pipelines,
    targets: Targets,
    size: (u32, u32),
    chunks: HashMap<ChunkPos, GpuChunk>,
}

/// Six planes (xyz = inward normal, w = offset) from a view-projection matrix.
fn frustum_planes(m: Mat4) -> [Vec4; 6] {
    let [r0, r1, r2, r3] = [m.row(0), m.row(1), m.row(2), m.row(3)];
    [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2]
}

/// False only when the box lies entirely outside one plane.
fn box_visible(planes: &[Vec4; 6], min: Vec3, max: Vec3) -> bool {
    planes.iter().all(|p| {
        let farthest = Vec3::new(
            if p.x >= 0.0 { max.x } else { min.x },
            if p.y >= 0.0 { max.y } else { min.y },
            if p.z >= 0.0 { max.z } else { min.z },
        );
        p.truncate().dot(farthest) + p.w >= 0.0
    })
}

fn projection(fov_degrees: f32, aspect: f32, far: f32) -> Mat4 {
    glam::camera::rh::proj::directx::perspective(fov_degrees.to_radians(), aspect, 0.05, far)
}

fn view_projection(view: &View, aspect: f32) -> Mat4 {
    let far = ((view.radius + 3) * SIZE) as f32 + HEIGHT as f32;
    projection(view.fov, aspect, far) * glam::camera::rh::view::look_to_mat4(view.eye, view.direction, Vec3::Y)
}

/// The sun's orthographic view of the area around the viewer. It moves in
/// whole shadow texels so edges do not crawl while walking.
fn light_view_projection(eye: Vec3, light: Vec3, size: u32, reach: f32) -> Mat4 {
    let look = glam::camera::rh::view::look_to_mat4(eye + light * 220.0, -light, Vec3::Z);
    let r = reach;
    let ortho = glam::camera::rh::proj::directx::orthographic(-r, r, -r, r, 1.0, 440.0);
    let matrix = ortho * look;
    let half = size as f32 / 2.0;
    let origin = matrix.project_point3(Vec3::ZERO) * half;
    let snap = (origin.round() - origin) / half;
    Mat4::from_translation(Vec3::new(snap.x, snap.y, 0.0)) * matrix
}

/// The twelve edges of a block, slightly enlarged so they stay visible.
fn outline_edges(cell: IVec3) -> [[f32; 3]; 24] {
    let lo = cell.as_vec3() - Vec3::splat(0.003);
    let corner = |i: usize| {
        let pick = |bit: usize, v: f32| v + if i & bit != 0 { 1.006 } else { 0.0 };
        [pick(1, lo.x), pick(2, lo.y), pick(4, lo.z)]
    };
    const EDGES: [(usize, usize); 12] =
        [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
    std::array::from_fn(|i| {
        let (a, b) = EDGES[i / 2];
        corner(if i % 2 == 0 { a } else { b })
    })
}

fn upload(device: &wgpu::Device, mesh: &MeshData) -> Option<GpuMesh> {
    if mesh.indices.is_empty() {
        return None;
    }
    let buffer = |contents: &[u8], usage| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents, usage })
    };
    Some(GpuMesh {
        vertices: buffer(bytemuck::cast_slice(&mesh.vertices), wgpu::BufferUsages::VERTEX),
        indices: buffer(bytemuck::cast_slice(&mesh.indices), wgpu::BufferUsages::INDEX),
        count: mesh.indices.len() as u32,
    })
}

fn texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn entry(binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None }
}

const UNIFORM: wgpu::BindingType = wgpu::BindingType::Buffer {
    ty: wgpu::BufferBindingType::Uniform,
    has_dynamic_offset: false,
    min_binding_size: None,
};

fn sampled(sample_type: wgpu::TextureSampleType) -> wgpu::BindingType {
    wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }
}

const FILTERED: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: true };

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource],
) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> = resources
        .iter()
        .enumerate()
        .map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource: resource.clone() })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries })
}

fn create_targets(
    device: &wgpu::Device,
    layouts: &Layouts,
    sampler: &wgpu::Sampler,
    post_uniform: &wgpu::Buffer,
    width: u32,
    height: u32,
) -> Targets {
    use wgpu::TextureUsages as U;
    let scene = texture(device, width, height, SCENE_FORMAT, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING | U::COPY_SRC);
    let scene_copy = texture(device, width, height, SCENE_FORMAT, U::TEXTURE_BINDING | U::COPY_DST);
    let depth = texture(device, width, height, DEPTH_FORMAT, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING)
        .create_view(&Default::default());
    let scene_view = scene.create_view(&Default::default());
    let copy_view = scene_copy.create_view(&Default::default());
    let water_group = group(
        device,
        &layouts.water,
        &[
            wgpu::BindingResource::TextureView(&copy_view),
            wgpu::BindingResource::Sampler(sampler),
            wgpu::BindingResource::TextureView(&depth),
        ],
    );
    let post_group = group(
        device,
        &layouts.post,
        &[
            wgpu::BindingResource::TextureView(&scene_view),
            wgpu::BindingResource::Sampler(sampler),
            post_uniform.as_entire_binding(),
        ],
    );
    Targets { scene, scene_view, scene_copy, depth, water_group, post_group }
}

/// The depth texture the sun draws into, and how shaders read it.
fn shadow_target(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    size: u32,
) -> (wgpu::TextureView, wgpu::BindGroup) {
    use wgpu::TextureUsages as U;
    let view = texture(device, size, size, DEPTH_FORMAT, U::RENDER_ATTACHMENT | U::TEXTURE_BINDING)
        .create_view(&Default::default());
    let resources = [wgpu::BindingResource::TextureView(&view), wgpu::BindingResource::Sampler(sampler)];
    let group = group(device, layout, &resources);
    (view, group)
}

/// How one pipeline differs from the others.
struct Recipe<'a> {
    vs: &'a str,
    fs: Option<&'a str>,
    layouts: &'a [&'a wgpu::BindGroupLayout],
    buffer: Option<wgpu::VertexBufferLayout<'a>>,
    target: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
    cull: Option<wgpu::Face>,
    /// (write depth, comparison); None for passes without a depth buffer.
    depth: Option<(bool, wgpu::CompareFunction)>,
    topology: wgpu::PrimitiveTopology,
    bias: wgpu::DepthBiasState,
}

fn build(device: &wgpu::Device, shader: &wgpu::ShaderModule, recipe: Recipe) -> wgpu::RenderPipeline {
    let groups: Vec<Option<&wgpu::BindGroupLayout>> = recipe.layouts.iter().map(|&l| Some(l)).collect();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    let targets = [Some(wgpu::ColorTargetState {
        format: recipe.target,
        blend: recipe.blend,
        write_mask: wgpu::ColorWrites::ALL,
    })];
    let buffers: Vec<Option<wgpu::VertexBufferLayout>> = recipe.buffer.into_iter().map(Some).collect();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(recipe.vs),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(recipe.vs),
            compilation_options: Default::default(),
            buffers: &buffers,
        },
        primitive: wgpu::PrimitiveState { cull_mode: recipe.cull, topology: recipe.topology, ..Default::default() },
        depth_stencil: recipe.depth.map(|(write, compare)| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: recipe.bias,
        }),
        multisample: Default::default(),
        fragment: recipe.fs.map(|fs| wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs),
            compilation_options: Default::default(),
            // The shadow map has no colour buffer.
            targets: if recipe.vs == "vs_shadow" { &[] } else { &targets },
        }),
        multiview_mask: None,
        cache: None,
    })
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
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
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

        let globals_layout = layout(&[entry(0, Stage::VERTEX_FRAGMENT, UNIFORM)]);
        let shadow_layout = layout(&[
            entry(0, Stage::FRAGMENT, sampled(wgpu::TextureSampleType::Depth)),
            entry(1, Stage::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)),
        ]);
        let layouts = Layouts {
            water: layout(&[
                entry(0, Stage::FRAGMENT, sampled(FILTERED)),
                entry(1, Stage::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(2, Stage::FRAGMENT, sampled(wgpu::TextureSampleType::Depth)),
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
        let globals_group = group(&device, &globals_layout, &[globals.as_entire_binding()]);
        let hand_group = group(&device, &globals_layout, &[hand_globals.as_entire_binding()]);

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

        let chunk_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Uint8x4, 2 => Uint8x4];
        let fx_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Float32x4];
        let ui_attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Unorm8x4];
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
                    buffer: vertex(size_of::<UiVertex>(), &ui_attributes),
                    target: format,
                    blend: alpha,
                    ..plain()
                },
            ),
        };
        let targets = create_targets(&device, &layouts, &sampler, &post_uniform, width, height);

        Self {
            device,
            queue,
            globals,
            globals_group,
            hand_globals,
            hand_group,
            shadow_view,
            shadow_layout,
            compare_sampler,
            shadow_quality: 3,
            shadow_group,
            post_uniform,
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
        self.targets = create_targets(&self.device, &self.layouts, &self.sampler, &self.post_uniform, width, height);
    }

    /// Resizes the shadow map when the setting changes.
    pub fn set_shadow_quality(&mut self, quality: i32) {
        if quality != self.shadow_quality {
            self.shadow_quality = quality;
            let size = SHADOWS[quality as usize].0;
            (self.shadow_view, self.shadow_group) =
                shadow_target(&self.device, &self.shadow_layout, &self.compare_sampler, size);
        }
    }

    pub fn set_chunk(&mut self, pos: ChunkPos, mesh: &ChunkMesh) {
        let chunk = GpuChunk { solid: upload(&self.device, &mesh.solid), water: upload(&self.device, &mesh.water) };
        self.chunks.insert(pos, chunk);
    }

    pub fn remove_chunk(&mut self, pos: ChunkPos) {
        self.chunks.remove(&pos);
    }

    pub fn clear_chunks(&mut self) {
        self.chunks.clear();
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

    fn write_globals(&self, frame: &Frame) -> (Mat4, Mat4) {
        let (view, sky) = (&frame.view, &frame.sky);
        let aspect = self.size.0 as f32 / self.size.1 as f32;
        let view_proj = view_projection(view, aspect);
        let (size, spread, taps, radius) = SHADOWS[view.shadows as usize];
        let light_view_proj = light_view_projection(view.eye, sky.light_direction, size, spread);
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
            moon: [sky.moon_phase, 0.0, 0.0, 0.0],
        };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        // The hand lives in camera space, so it needs only the lens.
        globals.view_proj = projection(HAND_FOV, aspect, 10.0).to_cols_array_2d();
        self.queue.write_buffer(&self.hand_globals, 0, bytemuck::bytes_of(&globals));
        // Where the sun falls on the screen, for the lens flare.
        let sun = view_proj * sky.sun_direction.extend(0.0);
        let ahead = sun.w > 0.0;
        let at = if ahead { [sun.x / sun.w * 0.5 + 0.5, 0.5 - sun.y / sun.w * 0.5] } else { [0.0; 2] };
        let flare = if ahead { view.flare } else { 0.0 };
        let post = [view.time, flag(view.underwater), view.heat, 0.0, at[0], at[1], flare, aspect];
        self.queue.write_buffer(&self.post_uniform, 0, bytemuck::cast_slice(&post));
        (view_proj, light_view_proj)
    }

    /// Draws a frame into `target` and returns how many chunks were drawn.
    pub fn render(&self, target: &wgpu::TextureView, frame: &Frame) -> usize {
        let (view_proj, light_view_proj) = self.write_globals(frame);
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
        fn draw(pass: &mut wgpu::RenderPass, mesh: &GpuMesh) {
            pass.set_vertex_buffer(0, mesh.vertices.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..mesh.count, 0, 0..1);
        }

        let p = &self.pipelines;
        let t = &self.targets;
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let mut encoder = self.device.create_command_encoder(&Default::default());

        if frame.view.shadows > 0 {
            let mut pass = begin(&mut encoder, &[], Some(depth(&self.shadow_view, true)));
            pass.set_pipeline(&p.shadow);
            pass.set_bind_group(0, &self.globals_group, &[]);
            for mesh in self.visible(light_view_proj, frame.view.eye).iter().filter_map(|c| c.solid.as_ref()) {
                draw(&mut pass, mesh);
            }
        }
        {
            let mut pass = begin(&mut encoder, &attach(&t.scene_view, clear), Some(depth(&t.depth, true)));
            pass.set_bind_group(0, &self.globals_group, &[]);
            pass.set_pipeline(&p.sky);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&p.solid);
            pass.set_bind_group(1, &self.shadow_group, &[]);
            for mesh in visible.iter().filter_map(|c| c.solid.as_ref()) {
                draw(&mut pass, mesh);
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
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..frame.ui.len() as u32, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
        visible.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frustum_keeps_what_is_ahead_and_drops_what_is_behind() {
        let view = View {
            eye: Vec3::new(0.0, 60.0, 0.0),
            direction: Vec3::X,
            underwater: false,
            headlamp: false,
            time: 0.0,
            radius: 8,
            fov: 75.0,
            shadows: 3,
            clouds: true,
            torch: None,
            flare: 0.0,
            heat: 0.0,
        };
        let planes = frustum_planes(view_projection(&view, 16.0 / 9.0));
        let visible = |x: f32| box_visible(&planes, Vec3::new(x, 0.0, -8.0), Vec3::new(x + 16.0, 128.0, 8.0));
        assert!(visible(32.0));
        assert!(!visible(-64.0));
    }

    #[test]
    fn the_shadow_map_covers_the_viewer() {
        let eye = Vec3::new(1234.5, 64.0, -987.25);
        let matrix = light_view_projection(eye, Vec3::new(0.3, 0.9, 0.3).normalize(), 2048, 72.0);
        let p = matrix.project_point3(eye);
        assert!(p.x.abs() < 0.01 && p.y.abs() < 0.01 && (0.0..1.0).contains(&p.z), "{p}");
    }
}
