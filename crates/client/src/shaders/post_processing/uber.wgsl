struct Settings {
    vignette_color: vec4f,
    vignette: vec4f,
    log_lut: vec4f,
    dithering: vec4f,
    vignette_center: vec2f,
    bloom_texel: vec2f,
    bloom: vec2f,
    main_size: vec2f,
    chromatic_aberration: f32,
    largest_circle: f32,
    edge_of_a_circle: f32,
    has_vignette: u32,
    has_dithering: u32,
}

@group(0) @binding(0) var<uniform> stored: Settings;
@group(0) @binding(7) var spectrum: texture_2d<f32>;
@group(0) @binding(8) var blurred: texture_2d<f32>;
@group(0) @binding(9) var circles: texture_2d<f32>;

var<private> settings: Settings;

fn begin(in: Fragment) {
    zero = in.zero;
    settings = Settings(
        kept_4(stored.vignette_color),
        kept_4(stored.vignette),
        kept_4(stored.log_lut),
        kept_4(stored.dithering),
        kept_2(stored.vignette_center),
        kept_2(stored.bloom_texel),
        kept_2(stored.bloom),
        kept_2(stored.main_size),
        kept_1(stored.chromatic_aberration),
        kept_1(stored.largest_circle),
        kept_1(stored.edge_of_a_circle),
        stored.has_vignette,
        stored.has_dithering,
    );
}

struct Seen {
    color: vec3f,
    blurred: vec3f,
    share: f32,
}

fn seen_through_the_lens(uv: vec2f) -> Seen {
    let from_middle = fma(uv, vec2f(2.0), vec2f(-1.0));
    let bent = kept_2(dot_2(from_middle, from_middle) * from_middle);
    let end = kept_2(bent * settings.chromatic_aberration);
    let pixels = -end * settings.main_size * 0.5;
    let samples = min(max(i32(sqrt(dot_2(pixels, pixels))), 3), 16);
    let step = kept_2(-end / f32(samples));
    let is_blurred = settings.largest_circle > 0.0;
    let margin = settings.edge_of_a_circle;
    var place = uv;
    var sum = vec3f(0.0);
    var weights = vec3f(0.0);
    var blurred_sum = vec4f(0.0);
    var far = 0.0;
    for (var index = 0; index < samples; index += 1) {
        let weight = smooth_at(spectrum, vec2f(kept_1(f32(index) + 0.5) / f32(samples), 0.0));
        sum = fma(smooth_at(main_texture, place), weight, sum);
        weights = weights + weight;
        if is_blurred {
            blurred_sum = fma(textureSampleLevel(blurred, smooth_sampler, place, 0.0), vec4f(weight, 1.0), blurred_sum);
            far = with_the_far(smooth_at(circles, place).r, margin, far);
        }
        place = step + place;
    }
    let behind = kept_1(far / f32(samples));
    let in_front = kept_1(blurred_sum.a / f32(samples));
    let share = fma(-behind, in_front, kept_1(in_front + behind));
    return Seen(sum / weights, kept(blurred_sum.rgb / weights), share);
}

fn with_the_far(circle: f32, margin: f32, so_far: f32) -> f32 {
    let half = kept_1(circle - 0.5);
    let share = saturate(kept_1(1.0 / margin) * fma(kept_1(half + half), settings.largest_circle, -margin));
    return fma(fma(share, -2.0, 3.0), kept_1(share * share), so_far);
}

fn vignetted(color: vec3f, uv: vec2f) -> vec3f {
    let from_center = kept(vec3f(uv - settings.vignette_center, settings.main_size.x / settings.main_size.y - 1.0));
    let away = abs(from_center.xy) * settings.vignette.x;
    let wider = fma(settings.vignette.w, from_center.z, 1.0);
    let rounded = exp2(log2(vec2f(wider * away.x, away.y)) * settings.vignette.z);
    let light = exp2(log2(max(kept_1(1.0 - kept_1(dot_2(rounded, rounded))), 0.0)) * settings.vignette.y);
    return kept(color) * fma(vec3f(light), kept(1.0 - settings.vignette_color.rgb), settings.vignette_color.rgb);
}

fn graded(color: vec3f) -> vec3f {
    let table = settings.log_lut;
    let log_color = log2(fma(color * table.w, vec3f(5.55555582), vec3f(0.0479959995)));
    let place = saturate(fma(log_color, vec3f(0.0734997839), vec3f(0.386036009)));
    let blue = place.b * table.z;
    let slice = floor(blue);
    let in_slice = fma(place.rg * table.z, table.xy, table.xy * 0.5);
    let first = vec2f(fma(slice, table.y, in_slice.x), in_slice.y);
    let low = smooth_at(third_texture, first);
    let high = smooth_at(third_texture, vec2f(table.y, 0.0) + first);
    return saturate(fma(vec3f(fma(place.b, table.z, -slice)), kept(high - low), low));
}

fn gamma_from_linear(color: vec3f) -> vec3f {
    return max(fma(exp2(log2(color) * 0.416666657), vec3f(1.05499995), vec3f(-0.0549999997)), vec3f(0.0));
}

@fragment
fn uber(in: Fragment) -> @location(0) vec4f {
    begin(in);
    var color = smooth_at(main_texture, in.uv);
    var seen = Seen();
    if settings.chromatic_aberration > 0.0 {
        seen = seen_through_the_lens(in.uv);
        color = seen.color;
    }
    let glow = kept(upsampled(second_texture, in.uv, settings.bloom_texel, settings.bloom.x) * settings.bloom.y);
    if settings.largest_circle > 0.0 {
        let sharp = kept(color * over_gamma(color));
        color = fma(glow, vec3f(0.0625), fma(vec3f(seen.share), kept(seen.blurred - sharp), sharp));
    } else {
        color = fma(color, over_gamma(color), glow * 0.0625);
    }
    if settings.has_vignette != 0u {
        color = vignetted(color, in.uv);
    }
    color = gamma_from_linear(graded(color));
    if settings.has_dithering != 0u {
        color = fma(vec3f(dither(in.uv, settings.dithering)), vec3f(0.00392156886), color);
    }
    return vec4f(color, 1.0);
}
