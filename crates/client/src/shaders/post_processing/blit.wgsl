@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var point_sampler: sampler;
@group(0) @binding(3) var main_texture: texture_2d<f32>;
@group(0) @binding(4) var second_texture: texture_2d<f32>;
@group(0) @binding(5) var third_texture: texture_2d<f32>;
@group(0) @binding(6) var fourth_texture: texture_2d<f32>;

struct Fragment {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) zero: u32,
}

var<private> zero: u32;

const CORNERS = array<vec2f, 6>(
    vec2f(0.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0), vec2f(0.0, 0.0), vec2f(1.0, 1.0), vec2f(1.0, 0.0),
);

@vertex
fn cover(@builtin(vertex_index) index: u32) -> Fragment {
    let uv = CORNERS[index];
    return Fragment(vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv, index >> 8u);
}

@vertex
fn cover_upright(@builtin(vertex_index) index: u32) -> Fragment {
    let uv = CORNERS[index];
    return Fragment(vec4f(uv.x * 2.0 - 1.0, uv.y * 2.0 - 1.0, 0.0, 1.0), uv, index >> 8u);
}

// The game's shader marks every step as exact. Shaders in this language cannot, and a graphics card merges "add, then
// multiply" where it can, which rounds differently.
// The settings go through `kept` as well: once they have stayed the same for some pictures, the driver compiles the
// shader again with them as constants, and divides more precisely than the card. A zero from the settings would become
// such a constant too.
fn kept(value: vec3f) -> vec3f {
    return bitcast<vec3f>(bitcast<vec3u>(value) ^ vec3u(zero));
}

fn kept_2(value: vec2f) -> vec2f {
    return bitcast<vec2f>(bitcast<vec2u>(value) ^ vec2u(zero));
}

fn kept_4(value: vec4f) -> vec4f {
    return bitcast<vec4f>(bitcast<vec4u>(value) ^ vec4u(zero));
}

fn kept_1(value: f32) -> f32 {
    return bitcast<f32>(bitcast<u32>(value) ^ zero);
}

fn smooth_at(picture: texture_2d<f32>, uv: vec2f) -> vec3f {
    return textureSampleLevel(picture, smooth_sampler, uv, 0.0).rgb;
}

fn dot_2(a: vec2f, b: vec2f) -> f32 {
    return fma(a.y, b.y, a.x * b.x);
}

fn dot_3(a: vec3f, b: vec3f) -> f32 {
    return fma(a.z, b.z, dot_2(a.xy, b.xy));
}

fn over_gamma(color: vec3f) -> vec3f {
    return fma(color, fma(color, vec3f(0.305306017), vec3f(0.682171106)), vec3f(0.0125228781));
}

fn dither(uv: vec2f, coordinates: vec4f) -> f32 {
    let noise = textureSampleLevel(fourth_texture, point_sampler, fma(uv, coordinates.xy, coordinates.zw), 0.0).r;
    let value = fma(noise, 2.0, -1.0);
    return kept_1(1.0 - sqrt(kept_1(1.0 - abs(value)))) * sign(value);
}

fn upsampled(picture: texture_2d<f32>, uv: vec2f, texel: vec2f, scale: f32) -> vec3f {
    let step = vec4f(texel, -texel.x, 0.0);
    let two = vec3f(2.0);
    var sum = smooth_at(picture, fma(-step.xy, vec2f(scale), uv));
    sum = fma(smooth_at(picture, fma(-step.wy, vec2f(scale), uv)), two, sum);
    sum = sum + smooth_at(picture, fma(-step.zy, vec2f(scale), uv));
    sum = fma(smooth_at(picture, fma(step.zw, vec2f(scale), uv)), two, sum);
    sum = fma(smooth_at(picture, uv), vec3f(4.0), sum);
    sum = fma(smooth_at(picture, fma(step.xw, vec2f(scale), uv)), two, sum);
    sum = sum + smooth_at(picture, fma(step.zy, vec2f(scale), uv));
    sum = fma(smooth_at(picture, fma(step.wy, vec2f(scale), uv)), two, sum);
    return smooth_at(picture, fma(step.xy, vec2f(scale), uv)) + sum;
}

@fragment
fn turn_over(in: Fragment) -> @location(0) vec4f {
    let last_row = i32(textureDimensions(main_texture).y) - 1;
    let place = vec2i(in.position.xy);
    return vec4f(textureLoad(main_texture, vec2i(place.x, last_row - place.y), 0).rgb, 1.0);
}
