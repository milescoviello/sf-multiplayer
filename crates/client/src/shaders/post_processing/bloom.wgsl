struct Settings {
    curve: vec3f,
    threshold: f32,
    main_texel: vec2f,
    prefilter_offset: f32,
    sample_scale: f32,
}

@group(0) @binding(0) var<uniform> stored: Settings;

var<private> settings: Settings;

fn begin(in: Fragment) {
    zero = in.zero;
    settings = Settings(
        kept(stored.curve),
        kept_1(stored.threshold),
        kept_2(stored.main_texel),
        kept_1(stored.prefilter_offset),
        kept_1(stored.sample_scale),
    );
}

const BRIGHTEST = 65504.0;

@fragment
fn prefilter(in: Fragment) -> @location(0) vec4f {
    begin(in);
    let at = fma(settings.main_texel, vec2f(settings.prefilter_offset), in.uv);
    let seen = min(smooth_at(main_texture, at), vec3f(BRIGHTEST));
    let color = seen * over_gamma(seen);
    let brightness = max(max(color.b, color.g), color.r);
    let soft = min(max(kept_1(brightness - settings.curve.x), 0.0), settings.curve.y);
    let share = max(kept_1(brightness - settings.threshold), kept_1(soft * kept_1(soft * settings.curve.z))) / max(brightness, 1e-5);
    return vec4f(kept_1(share) * kept(color), 0.0);
}

@fragment
fn downsample(in: Fragment) -> @location(0) vec4f {
    begin(in);
    let texel = settings.main_texel;
    var sum = smooth_at(main_texture, fma(texel, vec2f(1.0, -1.0), in.uv))
        + smooth_at(main_texture, fma(texel, vec2f(-1.0), in.uv));
    sum = sum + smooth_at(main_texture, fma(texel, vec2f(-1.0, 1.0), in.uv));
    sum = smooth_at(main_texture, fma(texel, vec2f(1.0), in.uv)) + sum;
    return vec4f(kept(sum) * 0.25, 0.0);
}

@fragment
fn upsample(in: Fragment) -> @location(0) vec4f {
    begin(in);
    let sum = upsampled(main_texture, in.uv, settings.main_texel, settings.sample_scale);
    return vec4f(fma(sum, vec3f(0.0625), smooth_at(second_texture, in.uv)), 0.0);
}
