@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;

struct Fragment {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn place(@location(0) clip: vec2f, @location(1) uv: vec2f) -> Fragment {
    return Fragment(vec4f(clip, 0.0, 1.0), uv);
}

@fragment
fn picture(in: Fragment) -> @location(0) vec4f {
    return vec4f(textureSample(image, image_sampler, in.uv).rgb, 1.0);
}
