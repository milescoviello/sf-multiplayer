struct Camera {
    clip_from_world: mat4x4f,
}

@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

struct Vertex {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec4f,
    @location(3) uv: vec2f,
}

struct Instance {
    @location(4) row_x: vec4f,
    @location(5) row_y: vec4f,
    @location(6) row_z: vec4f,
    @location(7) color: vec4f,
    @location(8) emission: vec4f,
    @location(9) uv_scale_offset: vec4f,
    @location(10) metallic_cutoff: vec2f,
}

struct Fragment {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
    @location(1) uv: vec2f,
    @location(2) @interpolate(flat) emission: vec4f,
    @location(3) @interpolate(flat) metallic_cutoff: vec2f,
}

@vertex
fn place(vertex: Vertex, instance: Instance) -> Fragment {
    let local = vec4f(vertex.position, 1.0);
    let world = vec3f(dot(instance.row_x, local), dot(instance.row_y, local), dot(instance.row_z, local));
    var out: Fragment;
    out.position = camera.clip_from_world * vec4f(world, 1.0);
    out.color = vertex.color * instance.color;
    out.uv = vertex.uv * instance.uv_scale_offset.xy + instance.uv_scale_offset.zw;
    out.emission = instance.emission;
    out.metallic_cutoff = instance.metallic_cutoff;
    return out;
}

@vertex
fn place_sheet(vertex: Vertex, instance: Instance) -> Fragment {
    let local = vec4f(vertex.position, 1.0);
    let world = vec3f(dot(instance.row_z, local), dot(instance.row_y, local), -dot(instance.row_x, local));
    var out: Fragment;
    out.position = camera.clip_from_world * vec4f(world, 1.0);
    out.color = vertex.color * instance.color;
    out.uv = vertex.uv * instance.uv_scale_offset.xy + instance.uv_scale_offset.zw;
    out.emission = instance.emission;
    out.metallic_cutoff = instance.metallic_cutoff;
    return out;
}

@fragment
fn unlit(in: Fragment) -> @location(0) vec4f {
    return vec4f(in.color.rgb, 1.0);
}

@fragment
fn sprite(in: Fragment) -> @location(0) vec4f {
    let color = textureSample(image, image_sampler, in.uv) * in.color;
    return vec4f(color.rgb * color.a, color.a);
}

const NOT_REFLECTED = 0.779083699;
const AMBIENT = vec3f(1.0);

fn lit(in: Fragment, albedo: vec3f) -> vec3f {
    return albedo * NOT_REFLECTED * (1.0 - in.metallic_cutoff.x) * AMBIENT + in.emission.rgb;
}

@fragment
fn standard(in: Fragment) -> @location(0) vec4f {
    let color = textureSample(image, image_sampler, in.uv) * in.color;
    if color.a < in.metallic_cutoff.y {
        discard;
    }
    return vec4f(lit(in, color.rgb), 1.0);
}

@fragment
fn standard_fade(in: Fragment) -> @location(0) vec4f {
    let color = textureSample(image, image_sampler, in.uv) * in.color;
    return vec4f(lit(in, color.rgb), color.a);
}

@fragment
fn standard_transparent(in: Fragment) -> @location(0) vec4f {
    let color = textureSample(image, image_sampler, in.uv) * in.color;
    let not_reflected = NOT_REFLECTED * (1.0 - in.metallic_cutoff.x);
    return vec4f(lit(in, color.rgb * color.a), 1.0 - not_reflected + color.a * not_reflected);
}

@fragment
fn particle(in: Fragment) -> @location(0) vec4f {
    return 2.0 * in.color * in.emission * textureSample(image, image_sampler, in.uv);
}

@fragment
fn particle_soft(in: Fragment) -> @location(0) vec4f {
    let color = in.color * textureSample(image, image_sampler, in.uv);
    return vec4f(color.rgb * color.a, color.a);
}

@fragment
fn particle_premultiplied(in: Fragment) -> @location(0) vec4f {
    return in.color * textureSample(image, image_sampler, in.uv) * in.color.a;
}

// The scale of TextMeshPro's mobile distance field shader in a view without perspective.
const SHARPNESS = 1.5 * sqrt(2.0);

@fragment
fn letters(in: Fragment) -> @location(0) vec4f {
    let distance = textureSample(image, image_sampler, in.uv).a;
    let texels_per_pixel = length(dpdx(in.uv) * vec2f(textureDimensions(image)));
    let scale = SHARPNESS * in.metallic_cutoff.x / texels_per_pixel;
    let edge = (0.5 - in.metallic_cutoff.y) * scale - 0.5;
    let alpha = saturate(distance * scale - edge) * in.color.a;
    return vec4f(in.color.rgb * alpha, alpha);
}
