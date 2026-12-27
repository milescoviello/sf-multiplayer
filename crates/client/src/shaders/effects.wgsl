struct Settings {
    threshold: f32,
    sample_scale: f32,
    bloom: f32,
    exposure: f32,
    dither_scale: vec2f,
    dither_offset: vec2f,
}

@group(0) @binding(0) var<uniform> settings: Settings;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var source: texture_2d<f32>;
@group(0) @binding(3) var other: texture_2d<f32>;
@group(0) @binding(4) var grading: texture_2d<f32>;
@group(0) @binding(5) var noise: texture_2d<f32>;
@group(0) @binding(6) var noise_sampler: sampler;

struct Fragment {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn cover(@builtin(vertex_index) index: u32) -> Fragment {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0;
    return Fragment(vec4f(corner * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), corner);
}

fn linear_from_gamma(color: vec3f) -> vec3f {
    return color * (color * (color * 0.305306011 + 0.682171111) + 0.012522878);
}

fn gamma_from_linear(color: vec3f) -> vec3f {
    return max(1.055 * pow(max(color, vec3f(0.0)), vec3f(0.416666667)) - 0.055, vec3f(0.0));
}

fn taken(uv: vec2f) -> vec3f {
    return textureSampleLevel(source, smooth_sampler, uv, 0.0).rgb;
}

const BRIGHTEST = 65504.0;

@fragment
fn prefilter(in: Fragment) -> @location(0) vec4f {
    let color = linear_from_gamma(min(taken(in.uv), vec3f(BRIGHTEST)));
    let brightness = max(color.r, max(color.g, color.b));
    let knee = settings.threshold * 0.5 + 1e-5;
    let soft = clamp(brightness - (settings.threshold - knee), 0.0, knee * 2.0);
    let curve = 0.25 / knee * soft * soft;
    return vec4f(color * max(curve, brightness - settings.threshold) / max(brightness, 1e-5), 0.0);
}

@fragment
fn shrink(in: Fragment) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(source));
    let sum = taken(in.uv + texel * vec2f(-1.0, -1.0)) + taken(in.uv + texel * vec2f(1.0, -1.0))
        + taken(in.uv + texel * vec2f(-1.0, 1.0)) + taken(in.uv + texel);
    return vec4f(sum / 4.0, 0.0);
}

fn tent(uv: vec2f) -> vec3f {
    let step = settings.sample_scale / vec2f(textureDimensions(source));
    var sum = taken(uv) * 4.0;
    for (var side = -1.0; side < 2.0; side += 2.0) {
        sum += taken(uv + step * vec2f(side, 0.0)) * 2.0 + taken(uv + step * vec2f(0.0, side)) * 2.0;
        sum += taken(uv + step * vec2f(side, side)) + taken(uv + step * vec2f(side, -side));
    }
    return sum / 16.0;
}

@fragment
fn grow(in: Fragment) -> @location(0) vec4f {
    return vec4f(textureSampleLevel(other, smooth_sampler, in.uv, 0.0).rgb + tent(in.uv), 0.0);
}

const GRADING_SIZE = vec2f(1024.0, 32.0);

fn graded(color: vec3f) -> vec3f {
    let log_color = saturate(0.244161 * (log2(5.555556 * color + 0.047996) / log2(10.0)) + 0.386036);
    let slice = log_color.b * (GRADING_SIZE.y - 1.0);
    let first = floor(slice);
    let at = (log_color.rg * (GRADING_SIZE.y - 1.0) + 0.5) / GRADING_SIZE + vec2f(first / GRADING_SIZE.y, 0.0);
    let low = textureSampleLevel(grading, smooth_sampler, at, 0.0).rgb;
    let high = textureSampleLevel(grading, smooth_sampler, at + vec2f(1.0 / GRADING_SIZE.y, 0.0), 0.0).rgb;
    return mix(low, high, slice - first);
}

fn dither(uv: vec2f) -> f32 {
    let at = vec2f(uv.x, 1.0 - uv.y) * settings.dither_scale + settings.dither_offset;
    let value = textureSampleLevel(noise, noise_sampler, at, 0.0).r * 2.0 - 1.0;
    return sign(value) * (1.0 - sqrt(1.0 - abs(value))) / 255.0;
}

@fragment
fn finish(in: Fragment) -> @location(0) vec4f {
    let scene = linear_from_gamma(textureSampleLevel(other, smooth_sampler, in.uv, 0.0).rgb);
    let color = saturate(graded((scene + tent(in.uv) * settings.bloom) * settings.exposure));
    return vec4f(gamma_from_linear(color) + dither(in.uv), 1.0);
}

@fragment
fn copy(in: Fragment) -> @location(0) vec4f {
    return vec4f(taken(in.uv), 1.0);
}
