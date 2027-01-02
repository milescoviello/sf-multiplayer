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

const BATCHED = 2u;

struct Instance {
    @location(4) row_x: vec4f,
    @location(5) row_y: vec4f,
    @location(6) row_z: vec4f,
    @location(7) color: vec4f,
    @location(8) emission: vec4f,
    @location(9) uv_scale_offset: vec4f,
    @location(10) metallic_cutoff_smoothness: vec3f,
    @location(11) is_batched: u32,
}

struct Fragment {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
    @location(1) uv: vec2f,
    @location(2) @interpolate(flat) emission: vec4f,
    @location(3) @interpolate(flat) metallic_cutoff_smoothness: vec3f,
    @location(4) @interpolate(flat) material_color: vec4f,
}

// The card joins a product and the sum after it into one rounding unless it cannot tell what is between them; the
// processor rounds both.
fn kept(value: vec3f, zero: u32) -> vec3f {
    return bitcast<vec3f>(bitcast<vec3u>(value) ^ vec3u(zero));
}

// The order of the game's shaders: another one ends in other last bits. The engine places the corners of sprites it draws
// together on the processor.
fn placed(position: vec3f, instance: Instance) -> vec3f {
    let x = vec3f(instance.row_x.x, instance.row_y.x, instance.row_z.x);
    let y = vec3f(instance.row_x.y, instance.row_y.y, instance.row_z.y);
    let z = vec3f(instance.row_x.z, instance.row_y.z, instance.row_z.z);
    let origin = vec3f(instance.row_x.w, instance.row_y.w, instance.row_z.w);
    if instance.is_batched != 0u {
        let zero = instance.is_batched - BATCHED;
        let flat = kept(kept(x * position.x, zero) + kept(y * position.y, zero), zero);
        return kept(flat + kept(z * position.z, zero), zero) + origin;
    }
    return fma(z, position.zzz, fma(x, position.xxx, y * position.y)) + origin;
}

fn on_screen(world: vec3f) -> vec4f {
    let clip = camera.clip_from_world;
    return fma(clip[2], world.zzzz, fma(clip[0], world.xxxx, clip[1] * world.y)) + clip[3];
}

@vertex
fn place(vertex: Vertex, instance: Instance) -> Fragment {
    var out: Fragment;
    out.position = on_screen(placed(vertex.position, instance));
    out.color = vertex.color * instance.color;
    out.uv = vertex.uv * instance.uv_scale_offset.xy + instance.uv_scale_offset.zw;
    out.emission = instance.emission;
    out.metallic_cutoff_smoothness = instance.metallic_cutoff_smoothness;
    out.material_color = instance.color;
    return out;
}

@fragment
fn unlit(in: Fragment) -> @location(0) vec4f {
    return vec4f(in.material_color.rgb, 1.0);
}

@fragment
fn sprite(in: Fragment) -> @location(0) vec4f {
    let color = textureSample(image, image_sampler, in.uv) * in.color;
    return vec4f(color.rgb * color.a, color.a);
}

@fragment
fn picture(in: Fragment) -> @location(0) vec4f {
    return textureSample(image, image_sampler, in.uv) * in.color;
}

const NOT_REFLECTED = 0.779083699;
const AMBIENT = vec3f(1.0);

fn lit(in: Fragment, albedo: vec3f) -> vec3f {
    return albedo * NOT_REFLECTED * (1.0 - in.metallic_cutoff_smoothness.x) * AMBIENT + in.emission.rgb;
}

@fragment
fn standard(in: Fragment) -> @location(0) vec4f {
    let color = textureSample(image, image_sampler, in.uv) * in.material_color;
    if color.a < in.metallic_cutoff_smoothness.y {
        discard;
    }
    return vec4f(lit(in, color.rgb), 1.0);
}

@fragment
fn standard_fade(in: Fragment) -> @location(0) vec4f {
    let color = textureSample(image, image_sampler, in.uv) * in.material_color;
    return vec4f(lit(in, color.rgb), color.a);
}

@fragment
fn standard_transparent(in: Fragment) -> @location(0) vec4f {
    let color = textureSample(image, image_sampler, in.uv) * in.material_color;
    let not_reflected = NOT_REFLECTED * (1.0 - in.metallic_cutoff_smoothness.x);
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

@fragment
fn letters(in: Fragment) -> @location(0) vec4f {
    const SEEN_FROM = 0.001;
    let distance = textureSample(image, image_sampler, in.uv).a;
    let share = saturate(fma(distance, in.metallic_cutoff_smoothness.x, -in.metallic_cutoff_smoothness.y));
    if share < SEEN_FROM {
        discard;
    }
    return share * in.color;
}

struct Light {
    ambient: array<vec4f, 7>,
    eye: vec4f,
    toward_the_lamp: vec4f,
    lamp_color: vec4f,
}

@group(2) @binding(0) var<uniform> light: Light;
@group(2) @binding(1) var reflection: texture_cube<f32>;
@group(2) @binding(2) var reflection_sampler: sampler;

struct LitFragment {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) from_the_eye: vec3f,
    @location(2) normal: vec3f,
    @location(3) curved_ambient: vec3f,
    @location(4) @interpolate(flat) emission: vec4f,
    @location(5) @interpolate(flat) metallic_cutoff_smoothness: vec3f,
    @location(6) @interpolate(flat) material_color: vec4f,
}

fn normal_in_the_world(normal: vec3f, instance: Instance) -> vec3f {
    let x = instance.row_x.xyz;
    let y = instance.row_y.xyz;
    let z = instance.row_z.xyz;
    let turned = vec3f(dot(cross(y, z), normal), dot(cross(z, x), normal), dot(cross(x, y), normal));
    return normalize(turned) * sign(dot(x, cross(y, z)));
}

@vertex
fn place_in_the_light(vertex: Vertex, instance: Instance) -> LitFragment {
    let world = placed(vertex.position, instance);
    let normal = normal_in_the_world(vertex.normal, instance);
    let products = normal.yzzx * normal.xyzz;
    let curved = vec3f(
        dot(light.ambient[3], products),
        dot(light.ambient[4], products),
        dot(light.ambient[5], products),
    );
    var out: LitFragment;
    out.position = on_screen(world);
    out.uv = vertex.uv * instance.uv_scale_offset.xy + instance.uv_scale_offset.zw;
    out.from_the_eye = world - light.eye.xyz;
    out.normal = normal;
    out.curved_ambient = light.ambient[6].xyz * (normal.x * normal.x - normal.y * normal.y) + curved;
    out.emission = instance.emission;
    out.metallic_cutoff_smoothness = instance.metallic_cutoff_smoothness;
    out.material_color = instance.color;
    return out;
}

fn linear_to_gamma(color: vec3f) -> vec3f {
    return max(1.055 * exp2(log2(max(color, vec3f(0.0))) * 0.416666657) - 0.055, vec3f(0.0));
}

fn to_the_fifth(value: f32) -> f32 {
    let square = value * value;
    return value * (square * square);
}

@fragment
fn standard_in_the_light(in: LitFragment) -> @location(0) vec4f {
    const REFLECTED = 0.220916301;
    let color = textureSample(image, image_sampler, in.uv) * in.material_color;
    let metallic = in.metallic_cutoff_smoothness.x;
    let smoothness = in.metallic_cutoff_smoothness.z;
    if color.a < in.metallic_cutoff_smoothness.y {
        discard;
    }
    let specular_color = fma(vec3f(metallic), color.rgb - REFLECTED, vec3f(REFLECTED));
    let not_reflected = fma(-metallic, NOT_REFLECTED, NOT_REFLECTED);
    let diffuse_color = not_reflected * color.rgb;
    let normal = normalize(in.normal);
    let view = normalize(in.from_the_eye);
    let lamp = light.toward_the_lamp.xyz;
    let rough = 1.0 - smoothness;

    let straight = vec4f(normal, 1.0);
    let even = vec3f(
        dot(light.ambient[0], straight),
        dot(light.ambient[1], straight),
        dot(light.ambient[2], straight),
    );
    let ambient = linear_to_gamma(even + in.curved_ambient);
    let level = fma(-rough, 0.7, 1.7) * rough * 6.0;
    let mirrored = fma(normal, vec3f(-2.0 * dot(view, normal)), view);
    let sky = textureSampleLevel(reflection, reflection_sampler, mirrored, level).rgb;

    let between = lamp - view;
    let half_way = between * inverseSqrt(max(dot(between, between), 0.001));
    let seen = abs(dot(normal, -view));
    let lit_by = saturate(dot(normal, lamp));
    let facing = saturate(dot(normal, half_way));
    let toward = saturate(dot(lamp, half_way));

    let bend = 2.0 * (toward * toward) * rough - 0.5;
    let grazing = to_the_fifth(1.0 - seen);
    let diffuse = lit_by * (fma(bend, grazing, 1.0) * fma(bend, to_the_fifth(1.0 - lit_by), 1.0));

    let roughness = rough * rough;
    let smooth_part = fma(-rough, rough, 1.0);
    let hidden = seen * fma(lit_by, smooth_part, roughness) + lit_by * fma(seen, smooth_part, roughness);
    let visibility = 0.5 / (hidden + 0.00001);
    let square = roughness * roughness;
    let spread = fma(fma(facing, square, -facing), facing, 1.0);
    let distribution = square * 0.318309873 / fma(spread, spread, 1.00000001e-7);
    let shine = lit_by * sqrt(max(visibility * distribution * 3.14159274, 0.0001));

    let lamp_color = light.lamp_color.rgb;
    let fresnel = fma(1.0 - specular_color, vec3f(to_the_fifth(1.0 - toward)), specular_color);
    let from_the_lamp = fma(diffuse_color, ambient + diffuse * lamp_color, fresnel * (lamp_color * shine));
    let most = saturate(smoothness + (1.0 - not_reflected));
    let dimmed = sky * fma(-(roughness * 0.28), rough, 1.0);
    let found = fma(dimmed, fma(vec3f(grazing), most - specular_color, specular_color), from_the_lamp);
    return vec4f(found + in.emission.rgb, 1.0);
}
