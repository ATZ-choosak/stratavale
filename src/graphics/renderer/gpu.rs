//! Making buffers, textures, bind groups and pipelines.

use super::*;

pub(super) fn upload(device: &wgpu::Device, mesh: &MeshData) -> Option<GpuMesh> {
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
        opaque: mesh.opaque,
    })
}

pub(super) fn texture(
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

pub(super) fn entry(binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None }
}

pub(super) const UNIFORM: wgpu::BindingType = wgpu::BindingType::Buffer {
    ty: wgpu::BufferBindingType::Uniform,
    has_dynamic_offset: false,
    min_binding_size: None,
};

pub(super) fn sampled(sample_type: wgpu::TextureSampleType) -> wgpu::BindingType {
    wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }
}

pub(super) const FILTERED: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: true };

pub(super) fn group(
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

pub(super) fn create_targets(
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
pub(super) fn shadow_target(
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
pub(super) struct Recipe<'a> {
    pub(super) vs: &'a str,
    pub(super) fs: Option<&'a str>,
    pub(super) layouts: &'a [&'a wgpu::BindGroupLayout],
    pub(super) buffer: Option<wgpu::VertexBufferLayout<'a>>,
    pub(super) target: wgpu::TextureFormat,
    pub(super) blend: Option<wgpu::BlendState>,
    pub(super) cull: Option<wgpu::Face>,
    /// (write depth, comparison); None for passes without a depth buffer.
    pub(super) depth: Option<(bool, wgpu::CompareFunction)>,
    pub(super) topology: wgpu::PrimitiveTopology,
    pub(super) bias: wgpu::DepthBiasState,
}

pub(super) fn build(device: &wgpu::Device, shader: &wgpu::ShaderModule, recipe: Recipe) -> wgpu::RenderPipeline {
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
