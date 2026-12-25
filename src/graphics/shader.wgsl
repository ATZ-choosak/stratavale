struct Globals {
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    // xyz = eye, w = seconds
    camera: vec4<f32>,
    // xyz = toward the shadow-casting light, w = shadows on
    light_dir: vec4<f32>,
    // xyz = toward the sun, w = daylight
    sun_dir: vec4<f32>,
    // rgb = direct light, a = rain
    light_color: vec4<f32>,
    // rgb = ambient light, a = headlamp on
    ambient: vec4<f32>,
    // rgb = sky colour overhead, a = camera underwater
    zenith: vec4<f32>,
    // rgb = sky colour at the horizon, a = clouds on
    horizon: vec4<f32>,
    // x = fog start, y = fog end, zw = screen size
    fog: vec4<f32>,
    // x = snow lying on the ground, y = wind strength, z = shadow filter
    // radius in texels, w = shadow samples
    weather: vec4<f32>,
    // xyz = torch in the hand, w = on
    torch: vec4<f32>,
    // x = moon phase: 0 new, 0.5 full, y = season, z = how far one sees
    // under water
    moon: vec4<f32>,
    // The square of moving water: xy = its corner, z = its level, w = on.
    waves: vec4<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var tiles: texture_2d_array<f32>;
@group(0) @binding(2) var tile_sampler: sampler;
// The pictures of every model side by side.
@group(0) @binding(3) var skins: texture_2d<f32>;

@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_sampler: sampler_comparison;

@group(2) @binding(0) var scene_color: texture_2d<f32>;
@group(2) @binding(1) var scene_sampler: sampler;
@group(2) @binding(2) var scene_depth: texture_depth_2d;
// r = height, g = foam, b = water here.
@group(2) @binding(3) var waves: texture_2d<f32>;

// These two match the simulation.
const WAVE_GRID: i32 = 256;
const WAVE_CELL: f32 = 0.25;

const DEEP: vec3<f32> = vec3<f32>(0.004, 0.035, 0.085);
const SEA_TOP: f32 = 51.0;

// ---------------------------------------------------------------- helpers

fn hash3(p: vec3<f32>) -> f32 {
    var q = vec3<u32>(vec3<i32>(floor(p)));
    q = q * vec3<u32>(1597334673u, 3812015801u, 2798796415u);
    var h = (q.x ^ q.y ^ q.z) * 1597334673u;
    h ^= h >> 16u;
    return f32(h & 0xffffu) / 65535.0;
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash3(vec3<f32>(i, 3.0));
    let b = hash3(vec3<f32>(i + vec2<f32>(1.0, 0.0), 3.0));
    let c = hash3(vec3<f32>(i + vec2<f32>(0.0, 1.0), 3.0));
    let d = hash3(vec3<f32>(i + vec2<f32>(1.0, 1.0), 3.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn face_normal(face: u32) -> vec3<f32> {
    var normals = array<vec3<f32>, 6>(
        vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(-1.0, 0.0, 0.0),
        vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, -1.0, 0.0),
        vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 0.0, -1.0),
    );
    return normals[face];
}

// Sky colour in a direction, without sun, moon, stars or clouds.
fn sky_gradient(dir: vec3<f32>) -> vec3<f32> {
    let up = pow(clamp(dir.y, 0.0, 1.0), 0.55);
    var color = mix(globals.horizon.rgb, globals.zenith.rgb, up);
    let toward = max(dot(dir, globals.sun_dir.xyz), 0.0);
    let glow = pow(toward, 24.0) * 0.35 * (1.0 - globals.light_color.a) * globals.sun_dir.w;
    color += globals.light_color.rgb * glow;
    return color;
}

// The open water seen in a direction from below the surface: bright overhead
// with shafts of sun slanting down, dark beneath.
fn deep_water(dir: vec3<f32>) -> vec3<f32> {
    let down = clamp((SEA_TOP - globals.camera.y) / 40.0, 0.0, 1.0);
    let day = 0.12 + 0.88 * globals.sun_dir.w;
    let level = mix(vec3<f32>(0.016, 0.17, 0.23), vec3<f32>(0.007, 0.075, 0.145), down);
    let up = clamp(dir.y * 0.5 + 0.5, 0.0, 1.0);
    var color = level * (0.35 + 1.1 * up * up);
    let high = clamp(dir.y, 0.0, 1.0);
    let lean = dir.xz / max(dir.y + 0.35, 0.1) - globals.light_dir.xz * 0.5;
    let shafts = value_noise(vec2<f32>(atan2(lean.y, lean.x) * 5.0, globals.camera.w * 0.25));
    color += vec3<f32>(0.05, 0.2, 0.22) * (high * high * (0.5 + shafts * shafts * 1.6)) * (1.0 - 0.6 * down);
    return color * day;
}

fn apply_fog(color: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let offset = world - globals.camera.xyz;
    if globals.zenith.a > 0.5 {
        // Water takes the red out first.
        let far = length(offset);
        let kept = color * exp(-far * vec3<f32>(0.022, 0.005, 0.004));
        let murk = 1.0 - exp(-pow(far / globals.moon.z * 1.9, 1.6));
        return mix(kept, deep_water(offset / max(far, 0.001)), murk);
    }
    let d = length(offset.xz) + max(0.0, abs(offset.y) - 40.0);
    let amount = smoothstep(globals.fog.x, globals.fog.y, d);
    return mix(color, sky_gradient(normalize(vec3<f32>(offset.x, max(offset.y, 0.0), offset.z))), amount);
}

fn shadow_at(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    if globals.light_dir.w < 0.5 {
        return 1.0;
    }
    let clip = globals.light_view_proj * vec4<f32>(world + normal * 0.07, 1.0);
    let uv = clip.xy * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) || clip.z > 1.0 {
        return 1.0;
    }
    let texel = 1.0 / vec2<f32>(textureDimensions(shadow_map));
    // Samples spread over a disc on a golden-angle spiral, which gives a soft,
    // even edge. Each one is already blended between four texels.
    let taps = i32(globals.weather.w);
    // Most pixels are well inside light or shade: four samples round the edge
    // of the disc settle those.
    var edge = 0.0;
    let reach = globals.weather.z * texel;
    edge += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + vec2<f32>(reach.x, 0.0), clip.z);
    edge += textureSampleCompareLevel(shadow_map, shadow_sampler, uv - vec2<f32>(reach.x, 0.0), clip.z);
    edge += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + vec2<f32>(0.0, reach.y), clip.z);
    edge += textureSampleCompareLevel(shadow_map, shadow_sampler, uv - vec2<f32>(0.0, reach.y), clip.z);
    if edge == 0.0 || edge == 4.0 {
        return edge * 0.25;
    }
    var lit = 0.0;
    for (var i = 0; i < taps; i++) {
        let angle = f32(i) * 2.399963;
        let radius = sqrt((f32(i) + 0.5) / f32(taps)) * globals.weather.z;
        let at = uv + vec2<f32>(cos(angle), sin(angle)) * radius * texel;
        lit += textureSampleCompareLevel(shadow_map, shadow_sampler, at, clip.z);
    }
    return lit / f32(taps);
}

// ---------------------------------------------------------------- terrain

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<u32>,
    @location(2) light: vec4<u32>,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) ao: f32,
    @location(3) sky_light: f32,
    @location(4) @interpolate(flat) material: u32,
    @location(5) @interpolate(flat) face: u32,
    @location(6) glow: f32,
    // The picture this face shows, or -1 to use its colour.
    @location(7) @interpolate(flat) layer: i32,
    // Where on the model atlas, in texels, for faces painted from it.
    @location(8) skin: vec2<f32>,
};

// How far the wind pushes a point. It depends only on the position, so
// neighbouring leaf blocks stay joined while they move.
fn wind(p: vec3<f32>) -> vec3<f32> {
    let t = globals.camera.w;
    let strength = 0.04 * globals.weather.y;
    let x = sin(t * 1.7 + p.x * 0.9 + p.z * 0.6) * 0.7 + sin(t * 3.3 + p.y * 1.3 + p.z * 1.1) * 0.4;
    let z = sin(t * 1.4 + p.z * 0.8 - p.x * 0.5) * 0.6 + sin(t * 2.9 + p.y * 1.1 + p.x * 1.2) * 0.4;
    return vec3<f32>(x, 0.0, z) * strength;
}

fn moved(input: VertexIn) -> vec3<f32> {
    if (input.light.z & 8u) != 0u {
        return input.position + wind(input.position);
    }
    return input.position;
}

fn terrain_out(input: VertexIn, matrix: mat4x4<f32>) -> VertexOut {
    var out: VertexOut;
    // Textures use the resting position, so they move with the leaves.
    out.world = input.position;
    out.clip = matrix * vec4<f32>(moved(input), 1.0);
    out.color = vec3<f32>(input.color.rgb) / 255.0;
    out.ao = f32(input.light.x) / 3.0;
    out.sky_light = f32(input.light.y) / 15.0;
    out.material = input.color.a;
    out.face = input.light.z & 7u;
    out.layer = select(-1, i32(input.color.r), (input.light.z & 16u) != 0u);
    out.glow = f32(input.light.w) / 15.0;
    let c = input.color;
    out.skin = vec2<f32>(f32(c.r * 16u + (c.b & 15u)), f32(c.g * 16u + (c.b >> 4u)));
    if (input.light.z & 32u) != 0u {
        out.layer = -2;
    }
    return out;
}

@vertex
fn vs_main(input: VertexIn) -> VertexOut {
    return terrain_out(input, globals.view_proj);
}

@vertex
fn vs_shadow(input: VertexIn) -> VertexOut {
    return terrain_out(input, globals.light_view_proj);
}

// Plants and grass tufts, drawn as crossed cards.
fn is_card(material: u32) -> bool {
    return material == 7u || material == 8u;
}

// Where a point falls on its picture, in blocks; y runs down.
fn picture_uv(input: VertexOut) -> vec2<f32> {
    let p = input.world - face_normal(input.face) * 0.01;
    if is_card(input.material) {
        let u = clamp((fract(input.world.x) - 0.12) / 0.76, 0.001, 0.999);
        return vec2<f32>(u, clamp(1.0 - fract(input.world.y), 0.001, 0.999));
    }
    if input.face < 2u {
        return vec2<f32>(p.z, -p.y);
    }
    if input.face < 4u {
        return p.xz;
    }
    return vec2<f32>(p.x, -p.y);
}

// Clear pixels in the pictures of leaves, plants and glass.
fn is_hole(input: VertexOut) -> bool {
    let holed = input.material == 6u || input.material == 13u || is_card(input.material);
    if !holed || input.layer < 0 {
        return false;
    }
    return textureSampleLevel(tiles, tile_sampler, picture_uv(input), input.layer, 0.0).a < 0.5;
}
@fragment
fn fs_shadow(input: VertexOut) {
    if is_hole(input) {
        discard;
    }
}

fn lava_color(input: VertexOut, inside: vec3<f32>) -> vec3<f32> {
    let t = globals.camera.w;
    var uv = inside.xz;
    if input.face != 2u && input.face != 3u {
        // Sides pour downward.
        uv = vec2<f32>(inside.x + inside.z, inside.y + t * 0.5);
    }
    let cell = floor(uv * 8.0) / 8.0;
    let n = value_noise(cell * 1.1 + vec2<f32>(t * 0.12, t * 0.07)) * 0.65
        + value_noise(cell * 2.7 - vec2<f32>(t * 0.21, 0.0)) * 0.35;
    let crust = vec3<f32>(0.18, 0.012, 0.004);
    let hot = vec3<f32>(1.0, 0.16, 0.004);
    let white = vec3<f32>(1.6, 0.75, 0.08);
    var color = mix(crust, hot, smoothstep(0.28, 0.55, n));
    color = mix(color, white, smoothstep(0.62, 0.82, n));
    return color;
}

// Faces with holes in them: leaves, plants and glass.
@fragment
fn fs_main(input: VertexOut) -> @location(0) vec4<f32> {
    if is_hole(input) {
        discard;
    }
    return shade(input);
}

// Everything else. Never discarding lets hidden pixels be skipped unshaded.
@fragment
fn fs_solid(input: VertexOut) -> @location(0) vec4<f32> {
    return shade(input);
}

fn skin_at(texel: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(skins));
    return textureSampleLevel(skins, tile_sampler, texel / size, 0.0);
}

fn shade(input: VertexOut) -> vec4<f32> {
    // Sample just inside the block so the texel grid is stable on every face.
    let normal = face_normal(input.face);
    let inside = input.world - normal * 0.01;
    if input.material == 5u {
        return vec4<f32>(apply_fog(lava_color(input, inside), input.world), 1.0);
    }
    let texel = floor(inside * 16.0);
    let grain = hash3(texel);
    // Sampled for every pixel, so that neighbours agree on how small to read it.
    let picture = textureSample(tiles, tile_sampler, picture_uv(input), max(input.layer, 0)).rgb;
    var base = select(input.color, picture, input.layer >= 0);
    if input.layer == -2 {
        base = skin_at(input.skin).rgb;
    }
    // Green things change colour with the season. Pines stay as they are.
    if base.g > base.r * 1.08 && base.g > base.b * 1.15 && input.material != 22u {
        let season = globals.moon.y;
        if season == 0.0 {
            // Parched.
            base *= vec3<f32>(1.17, 1.0, 0.76);
        } else if season == 2.0 {
            base *= vec3<f32>(1.12, 0.98, 0.85);
        } else if season == 3.0 {
            base = mix(base, base.g * vec3<f32>(0.82, 0.8, 0.7), 0.7);
        }
    }
    // Snow settles on whatever faces the open sky.
    if globals.weather.x > 0.0 && input.face == 2u && input.sky_light > 0.9 && input.material != 2u && !is_card(input.material) {
        if hash3(floor(texel) + vec3<f32>(57.0)) < globals.weather.x * 1.25 - 0.12 {
            base = vec3<f32>(232.0, 240.0, 248.0) / 255.0;
        }
    }
    let albedo = to_linear(base);
    if input.material == 2u {
        let pulse = 1.1 + 0.15 * sin(globals.camera.w * 2.0 + grain * 6.0);
        return vec4<f32>(apply_fog(albedo * pulse, input.world), 1.0);
    }

    var sides = array<f32, 6>(0.78, 0.78, 1.0, 0.6, 0.88, 0.88);
    let ao = 0.4 + 0.6 * input.ao;
    let sky = pow(input.sky_light, 2.2);
    var light = globals.ambient.rgb * sky * sides[input.face] + vec3<f32>(0.012);

    // Direct light only reaches places that can see the sky.
    let facing = max(dot(normal, globals.light_dir.xyz), 0.0);
    if facing > 0.0 {
        let open = smoothstep(0.35, 0.9, input.sky_light);
        light += globals.light_color.rgb * facing * open * shadow_at(input.world, normal);
    }
    // Sunlight through the waves dances over whatever lies below.
    if globals.zenith.a > 0.5 && input.world.y < SEA_TOP && normal.y > -0.5 {
        let t = globals.camera.w;
        let p = input.world.xz + input.world.y * 0.35;
        let web = abs(value_noise(p * 1.1 + vec2<f32>(t * 0.5, t * 0.3)) - value_noise(p * 1.3 + vec2<f32>(9.0 - t * 0.4, t * 0.45)));
        let bright = pow(clamp(1.0 - web * 3.4, 0.0, 1.0), 4.0);
        light += (globals.light_color.rgb * 0.6 + globals.ambient.rgb * 0.4) * bright * sky * sides[input.face];
    }
    // Light scattered in the water reaches the sides and undersides too.
    if globals.zenith.a > 0.5 && input.world.y < SEA_TOP {
        light += globals.ambient.rgb * vec3<f32>(0.3, 0.45, 0.5) * input.sky_light;
    }
    light += vec3<f32>(1.25, 0.62, 0.26) * pow(input.glow, 2.0) * sides[input.face];
    if globals.torch.w > 0.5 {
        let away = distance(input.world, globals.torch.xyz);
        let reach = clamp(1.0 - away / 14.0, 0.0, 1.0);
        let flicker = 0.93 + 0.07 * sin(globals.camera.w * 11.0) * sin(globals.camera.w * 6.3);
        light += vec3<f32>(1.25, 0.66, 0.28) * reach * reach * flicker * sides[input.face];
    }
    if globals.ambient.a > 0.5 {
        let lamp = clamp(1.0 - distance(input.world, globals.camera.xyz) / 30.0, 0.0, 1.0);
        light += vec3<f32>(0.8, 0.76, 0.68) * lamp * lamp * sides[input.face];
    }
    return vec4<f32>(apply_fog(albedo * light * ao, input.world), 1.0);
}

// ---------------------------------------------------------------- water

// Height of the ripples: three layers of noise drifting different ways.
fn wave_height(p: vec2<f32>) -> f32 {
    let t = globals.camera.w;
    return value_noise(p * 0.6 + vec2<f32>(t * 0.45, t * 0.2))
        + 0.5 * value_noise(p.yx * 1.4 + vec2<f32>(-t * 0.6, t * 0.5))
        + 0.22 * value_noise(p * 3.1 + vec2<f32>(t * 0.3, -t * 1.1));
}

fn wave_normal(p: vec2<f32>) -> vec3<f32> {
    let e = 0.12;
    let here = wave_height(p);
    var slope = vec2<f32>(wave_height(p + vec2<f32>(e, 0.0)) - here, wave_height(p + vec2<f32>(0.0, e)) - here) / e;
    // Far water is calmer, which avoids shimmering.
    slope *= 0.11 / (1.0 + distance(globals.camera.xz, p) * 0.025);
    // Rain roughens the surface.
    let t = globals.camera.w;
    let drops = vec2<f32>(value_noise(p * 7.0 + t * 6.0), value_noise(p * 7.0 - t * 5.0)) - 0.5;
    slope += drops * 0.35 * globals.light_color.a;
    return normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
}

fn world_behind(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let p = globals.inv_view_proj * ndc;
    return p.xyz / p.w;
}

fn wave_cell(c: vec2<i32>) -> vec4<f32> {
    return textureLoad(waves, clamp(c, vec2<i32>(0), vec2<i32>(WAVE_GRID - 1)), 0);
}

// The simulation between cell centres.
fn wave_at(p: vec2<f32>) -> vec2<f32> {
    let q = (p - globals.waves.xy) / WAVE_CELL - 0.5;
    let c = vec2<i32>(floor(q));
    let f = fract(q);
    let a = mix(wave_cell(c).rg, wave_cell(c + vec2<i32>(1, 0)).rg, f.x);
    let b = mix(wave_cell(c + vec2<i32>(0, 1)).rg, wave_cell(c + vec2<i32>(1, 1)).rg, f.x);
    return mix(a, b, f.y);
}

// A finely divided sheet that takes the simulation's shape. It needs no
// vertex buffer: six corners for each cell, and dry cells fold to nothing.
@vertex
fn vs_wave(@builtin(vertex_index) index: u32) -> VertexOut {
    var corners = array<vec2<i32>, 6>(
        vec2<i32>(0, 0), vec2<i32>(0, 1), vec2<i32>(1, 1),
        vec2<i32>(0, 0), vec2<i32>(1, 1), vec2<i32>(1, 0),
    );
    let number = i32(index / 6u);
    let cell = vec2<i32>(number % WAVE_GRID, number / WAVE_GRID);
    let corner = cell + corners[index % 6u];
    let flat_at = globals.waves.xy + vec2<f32>(corner) * WAVE_CELL;
    let height = wave_at(flat_at).x;
    var out: VertexOut;
    out.world = vec3<f32>(flat_at.x, globals.waves.z + height, flat_at.y);
    out.clip = globals.view_proj * vec4<f32>(out.world, 1.0);
    if wave_cell(cell).b < 0.5 {
        out.clip = vec4<f32>(0.0);
    }
    out.sky_light = 1.0;
    out.face = 2u;
    out.glow = 0.0;
    return out;
}

@fragment
fn fs_water(input: VertexOut) -> @location(0) vec4<f32> {
    var normal = face_normal(input.face);
    if input.face == 2u {
        // The moving sheet stands in for the flat water here.
        if globals.waves.w > 0.5 && abs(input.world.y - globals.waves.z) < 0.2 {
            let c = vec2<i32>(floor((input.world.xz - globals.waves.xy) / WAVE_CELL));
            if all(c >= vec2<i32>(1)) && all(c < vec2<i32>(WAVE_GRID - 1)) && wave_cell(c).b > 0.5 {
                discard;
            }
        }
        normal = wave_normal(input.world.xz);
    }
    return water_color(input, normal, 0.0, 0.0);
}

@fragment
fn fs_wave(input: VertexOut) -> @location(0) vec4<f32> {
    let p = input.world.xz;
    let e = WAVE_CELL;
    let slope = vec2<f32>(
        wave_at(p + vec2<f32>(e, 0.0)).x - wave_at(p - vec2<f32>(e, 0.0)).x,
        wave_at(p + vec2<f32>(0.0, e)).x - wave_at(p - vec2<f32>(0.0, e)).x,
    ) / (2.0 * e);
    let fine = wave_normal(p);
    let normal = normalize(vec3<f32>(fine.x / fine.y - slope.x * 1.5, 1.0, fine.z / fine.y - slope.y * 1.5));
    let lifted = wave_at(p);
    return water_color(input, normal, lifted.x, lifted.y);
}

fn water_color(input: VertexOut, normal: vec3<f32>, lift: f32, froth: f32) -> vec4<f32> {
    let to_eye = globals.camera.xyz - input.world;
    let eye_distance = length(to_eye);
    let view = to_eye / eye_distance;

    let uv = input.clip.xy / globals.fog.zw;
    let limit = vec2<i32>(textureDimensions(scene_depth)) - vec2<i32>(1);
    let pixel = vec2<i32>(input.clip.xy);
    let straight = world_behind(uv, textureLoad(scene_depth, pixel, 0));
    let thickness = max(distance(straight, globals.camera.xyz) - eye_distance, 0.0);

    // Bend what lies behind, unless that would pick up something in front.
    var bent_uv = uv + normal.xz * 0.035 * clamp(thickness, 0.0, 1.0);
    let bent_pixel = clamp(vec2<i32>(bent_uv * globals.fog.zw), vec2<i32>(0), limit);
    if textureLoad(scene_depth, bent_pixel, 0) < input.clip.z {
        bent_uv = uv;
    }
    let behind = textureSampleLevel(scene_color, scene_sampler, bent_uv, 0.0).rgb;

    let daylight = input.sky_light * input.sky_light;
    let body = vec3<f32>(0.006, 0.07, 0.14) * (globals.ambient.rgb * 2.2 + globals.light_color.rgb * 0.4) * daylight
        + DEEP * 0.3;

    if dot(to_eye, face_normal(input.face)) < 0.0 {
        // Seen from below.
        return vec4<f32>(mix(behind, body, 0.25), 1.0);
    }

    let clarity = exp(-thickness * vec3<f32>(0.5, 0.18, 0.12));
    let refracted = mix(body, behind, clarity);

    var bounce = reflect(-view, normal);
    bounce.y = abs(bounce.y);
    var reflected = sky_gradient(bounce) * daylight + vec3<f32>(0.004);
    if globals.sun_dir.y > 0.0 || globals.sun_dir.w < 0.5 {
        let glint = pow(max(dot(bounce, globals.light_dir.xyz), 0.0), 220.0);
        reflected += globals.light_color.rgb * glint * 6.0 * daylight * shadow_at(input.world, vec3<f32>(0.0, 1.0, 0.0));
    }
    reflected += vec3<f32>(1.0, 0.5, 0.2) * pow(input.glow, 2.0) * 0.25;

    let fresnel = 0.03 + 0.97 * pow(1.0 - max(dot(normal, view), 0.0), 5.0);
    var color = mix(refracted, reflected, fresnel);

    // A thin line of foam where water meets land.
    let foam = (1.0 - smoothstep(0.05, 0.3, thickness)) * step(0.55, value_noise(input.world.xz * 5.0 + globals.camera.w));
    color = mix(color, globals.ambient.rgb * 1.6 * daylight, foam * 0.6);
    // Light comes through the thin tops of waves, and the troughs stay dark.
    color *= 1.0 + clamp(lift * 3.0, -0.35, 0.6);
    // Broken water, torn into patches.
    let torn = value_noise(input.world.xz * 6.0 + globals.camera.w * 0.7);
    let white = smoothstep(0.15, 0.9, froth * (0.35 + torn)) + smoothstep(0.07, 0.16, lift) * step(0.5, torn);
    let surf = (globals.ambient.rgb * 1.5 + globals.light_color.rgb * 0.35) * daylight;
    color = mix(color, surf, clamp(white, 0.0, 1.0) * 0.8);

    return vec4<f32>(apply_fog(color, input.world), 1.0);
}

// ---------------------------------------------------------------- sky

struct ScreenOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// One triangle covering the whole screen.
@vertex
fn vs_screen(@builtin(vertex_index) index: u32) -> ScreenOut {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return ScreenOut(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

// The moon as a lit ball, so its shape follows the phase.
fn moon_light(dir: vec3<f32>, toward: vec3<f32>) -> vec3<f32> {
    let radius = 0.042;
    let right = normalize(cross(toward, vec3<f32>(0.0, 0.0, 1.0)));
    let up = cross(right, toward);
    let p = vec2<f32>(dot(dir, right), dot(dir, up)) / radius;
    let r2 = dot(p, p);
    if dot(dir, toward) < 0.0 {
        return vec3<f32>(0.0);
    }
    let angle = globals.moon.x * 6.283185;
    let full = 0.5 - 0.5 * cos(angle);
    // A soft glow round it, stronger when more is lit.
    var color = vec3<f32>(0.035, 0.045, 0.07) * full * exp(-max(r2 - 1.0, 0.0) * 0.35);
    if r2 < 1.0 {
        let normal = vec3<f32>(p, sqrt(1.0 - r2));
        let sunlight = vec3<f32>(sin(angle), 0.0, -cos(angle));
        let lit = smoothstep(-0.06, 0.08, dot(normal, sunlight));
        let seas = 0.78 + 0.3 * value_noise(p * 3.2 + vec2<f32>(7.0, 3.0));
        let rim = smoothstep(1.0, 0.86, r2);
        // The dark part is only just there.
        color += mix(vec3<f32>(0.012, 0.016, 0.028), vec3<f32>(0.82, 0.86, 0.95) * seas, lit) * rim;
    }
    return color;
}

@fragment
fn fs_sky(input: ScreenOut) -> @location(0) vec4<f32> {
    let far = world_behind(input.uv, 1.0);
    let dir = normalize(far - globals.camera.xyz);
    if globals.zenith.a > 0.5 {
        return vec4<f32>(deep_water(dir), 1.0);
    }
    var color = sky_gradient(dir);
    let clear = 1.0 - globals.light_color.a;

    let sun = globals.sun_dir.xyz;
    let to_sun = dot(dir, sun);
    // Round sun with a soft rim and a halo; the moon opposite.
    color += vec3<f32>(9.0, 6.5, 3.0) * smoothstep(0.99915, 0.99945, to_sun) * clear;
    color += vec3<f32>(0.9, 0.6, 0.3) * pow(max(to_sun, 0.0), 600.0) * clear;
    color += moon_light(dir, -sun) * clear;

    let night = (1.0 - globals.sun_dir.w) * clear;
    if night > 0.01 && dir.y > 0.0 {
        let cell = dir * 190.0;
        let star = step(0.9975, hash3(cell)) * (1.0 - smoothstep(0.1, 0.4, length(fract(cell) - 0.5)));
        color += vec3<f32>(star * night * (0.5 + 0.5 * sin(globals.camera.w * 2.0 + hash3(cell * 3.0) * 40.0)));
    }

    if globals.horizon.a > 0.5 && dir.y > 0.015 {
        let height = 150.0 - globals.camera.y;
        if height > 0.0 {
            let drift = vec2<f32>(globals.camera.w * 1.4, globals.camera.w * 0.4);
            let p = (globals.camera.xz + dir.xz * height / dir.y + drift) / 6.0;
            let cell = floor(p);
            let n = value_noise(cell / 14.0) * 0.65 + value_noise(cell / 5.0) * 0.25 + value_noise(cell / 2.0) * 0.1;
            let cover = smoothstep(0.55 - 0.3 * globals.light_color.a, 0.7 - 0.2 * globals.light_color.a, n);
            let white = globals.ambient.rgb * 1.5 + globals.light_color.rgb * 0.3;
            let cloud = mix(white, globals.horizon.rgb * 0.75, globals.light_color.a);
            color = mix(color, cloud, cover * smoothstep(0.015, 0.2, dir.y) * 0.9);
        }
    }
    return vec4<f32>(color, 1.0);
}

// ---------------------------------------------------------------- final image

@group(0) @binding(0) var post_texture: texture_2d<f32>;
@group(0) @binding(1) var post_sampler: sampler;
struct Post {
    // x = seconds, y = underwater (2 behind a mask), z = heat
    state: vec4<f32>,
    // xy = the sun on screen, z = flare strength, w = width / height
    sun: vec4<f32>,
};

@group(0) @binding(2) var<uniform> post: Post;

// Light scattered inside the lens: a bright halo round the sun, a streak, and
// faint rings strung out through the middle of the picture.
fn flare(uv: vec2<f32>) -> vec3<f32> {
    let shape = vec2<f32>(post.sun.w, 1.0);
    let from_sun = (uv - post.sun.xy) * shape;
    var color = vec3<f32>(1.0, 0.72, 0.4) * (0.32 * exp(-length(from_sun) * 6.0));
    color += vec3<f32>(1.0, 0.82, 0.55) * 0.22 * exp(-abs(from_sun.y) * 90.0) * exp(-abs(from_sun.x) * 3.0);
    let axis = vec2<f32>(0.5) - post.sun.xy;
    // (place along the axis, size, colour)
    var places = array<f32, 5>(0.55, 0.95, 1.35, 1.7, 2.05);
    var sizes = array<f32, 5>(0.035, 0.018, 0.075, 0.028, 0.12);
    var tints = array<vec3<f32>, 5>(
        vec3<f32>(0.3, 0.8, 0.5), vec3<f32>(0.9, 0.6, 0.3), vec3<f32>(0.3, 0.45, 0.9),
        vec3<f32>(0.8, 0.4, 0.8), vec3<f32>(0.3, 0.7, 0.8),
    );
    for (var i = 0; i < 5; i++) {
        let d = length((uv - post.sun.xy - axis * places[i]) * shape) / sizes[i];
        let ring = smoothstep(1.0, 0.82, d) * (0.45 + 0.55 * smoothstep(0.35, 0.95, d));
        color += tints[i] * ring * 0.07;
    }
    return color * post.sun.z;
}

@fragment
fn fs_post(input: ScreenOut) -> @location(0) vec4<f32> {
    var uv = input.uv;
    if post.state.y > 0.5 && post.state.y < 1.5 {
        uv += vec2<f32>(sin(uv.y * 24.0 + post.state.x * 2.2), cos(uv.x * 20.0 + post.state.x * 1.8)) * 0.0018;
    }
    // Hot air wobbles, more toward the ground.
    if post.state.z > 0.0 {
        let low = smoothstep(0.3, 1.0, uv.y);
        uv.x += sin(uv.y * 90.0 - post.state.x * 7.0) * 0.0028 * post.state.z * low;
    }
    var color = textureSample(post_texture, post_sampler, uv).rgb;
    if post.state.y > 1.5 {
        color = color * vec3<f32>(0.92, 1.0, 1.04);
    } else if post.state.y > 0.5 {
        color = color * vec3<f32>(0.86, 0.97, 1.03) + vec3<f32>(0.0, 0.006, 0.012);
    }
    // Leave normal colours alone and roll off only the very bright.
    let knee = vec3<f32>(0.8);
    let rolled = knee + 0.2 * (1.0 - exp(-(color - knee) / 0.2));
    color = select(color, rolled, color > knee);
    if post.sun.z > 0.0 {
        color += flare(input.uv);
    }
    let edge = distance(input.uv, vec2<f32>(0.5));
    color *= 1.0 - 0.18 * smoothstep(0.45, 0.75, edge);
    return vec4<f32>(color, 1.0);
}

// ---------------------------------------------------------------- effects

// Particles, rain, block cracks and the player's hand. Colours arrive already
// lit; `data` is (u, v, kind, amount).
struct FxOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) data: vec4<f32>,
    @location(2) world: vec3<f32>,
};

@vertex
fn vs_fx(@location(0) position: vec3<f32>, @location(1) color: vec4<f32>, @location(2) data: vec4<f32>) -> FxOut {
    return FxOut(globals.view_proj * vec4<f32>(position, 1.0), color, data, position);
}

@fragment
fn fs_fx(input: FxOut) -> @location(0) vec4<f32> {
    if input.data.z > 2.5 {
        // A block face in the hand, on the ground or in a machine.
        let picture = textureSampleLevel(tiles, tile_sampler, input.data.xy, i32(input.data.w + 0.5), 0.0);
        if picture.a < 0.5 {
            discard;
        }
        return vec4<f32>(apply_fog(to_linear(picture.rgb * input.color.rgb), input.world), 1.0);
    }
    if input.data.z > 1.5 {
        let texel = skin_at(input.data.xy);
        if texel.a < 0.5 {
            discard;
        }
        return vec4<f32>(apply_fog(to_linear(texel.rgb * input.color.rgb), input.world), 1.0);
    }
    if input.data.z > 0.5 {
        // Cracks: jagged lines spreading from the middle as `amount` grows.
        let cell = floor(input.data.xy * 16.0);
        let from_centre = (cell + 0.5) / 16.0 - 0.5;
        let angle = atan2(from_centre.y, from_centre.x);
        let reach = length(from_centre) * 1.5;
        let wobble = value_noise(cell * 0.45) * 1.6;
        let spoke = abs(fract((angle / 6.2832) * 5.0 + wobble * 0.35) - 0.5);
        let ring = abs(fract(reach * 3.0 + wobble) - 0.5);
        let line = spoke < 0.09 || (ring < 0.09 && hash3(vec3<f32>(cell, 7.0)) < input.data.w);
        if !line || reach > input.data.w * 1.15 {
            discard;
        }
        return vec4<f32>(0.0, 0.0, 0.0, 0.72);
    }
    return vec4<f32>(apply_fog(to_linear(input.color.rgb), input.world), input.color.a);
}

// ---------------------------------------------------------------- overlays

// Interface, already in clip space.
struct UiOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
    // Where on the sheet of icons, or below zero for plain colour.
    @location(1) uv: vec2<f32>,
};

@group(0) @binding(0) var icon_sheet: texture_2d<f32>;
@group(0) @binding(1) var icon_sampler: sampler;

@vertex
fn vs_ui(@location(0) position: vec2<f32>, @location(1) color: vec4<f32>, @location(2) uv: vec2<f32>) -> UiOut {
    return UiOut(vec4<f32>(position, 0.0, 1.0), color, uv);
}

@fragment
fn fs_ui(input: UiOut) -> @location(0) vec4<f32> {
    if input.uv.x >= 0.0 {
        // Colours on the sheet are already multiplied by their alpha.
        let icon = textureSampleLevel(icon_sheet, icon_sampler, input.uv, 0.0);
        return vec4<f32>(to_linear(icon.rgb / max(icon.a, 0.001) * input.color.rgb), icon.a * input.color.a);
    }
    return vec4<f32>(to_linear(input.color.rgb), input.color.a);
}

// Outline around the targeted block.
@vertex
fn vs_line(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
    return globals.view_proj * vec4<f32>(position, 1.0);
}

@fragment
fn fs_line() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 0.85);
}
