struct Settings {
    balance: vec4f,
    lift: vec4f,
    inverse_gamma: vec4f,
    gain: vec4f,
    offset: vec4f,
    power: vec4f,
    slope_and_hue_shift: vec4f,
    channel_mixer_red: vec4f,
    channel_mixer_green: vec4f,
    channel_mixer_blue: vec4f,
    neutral_1: vec4f,
    neutral_2: vec4f,
    lut: vec4f,
    saturation: f32,
    contrast: f32,
}

@group(0) @binding(0) var<uniform> settings: Settings;

const SMALL = 9.99999975e-05;
const MIDDLE_GRAY = 0.413588405;
const LUMINANCE = vec3f(0.212599993, 0.715200007, 0.0722000003);
const HALF_STEP = 0.00390625;

fn times(color: vec3f, x: vec3f, y: vec3f, z: vec3f) -> vec3f {
    return kept(vec3f(dot_3(x, color), dot_3(y, color), dot_3(z, color)));
}

fn curves(at: f32, row: f32) -> vec4f {
    return saturate(textureSampleLevel(main_texture, smooth_sampler, vec2f(at, row), 0.0));
}

fn powered(color: vec3f, power: vec3f) -> vec3f {
    return select(color, kept(exp2(kept(kept(log2(color)) * power))), vec3f(0.0) < color);
}

fn hue_saturation_value(color: vec3f) -> vec3f {
    let is_green = vec4f(f32(color.g >= color.b));
    let p = fma(is_green, vec4f(color.gb - color.bg, 1.0, -1.0), vec4f(color.bg, -1.0, 0.666666687));
    let first = vec4f(p.xyw, color.r);
    let q = fma(vec4f(f32(color.r >= p.x)), vec4f(color.r, p.yzx) - first, first);
    let chroma = kept_1(q.x - min(q.y, q.w));
    let hue = abs(kept_1(kept_1(q.w - q.y) / kept_1(fma(chroma, 6.0, SMALL))) + q.z);
    return vec3f(hue, kept_1(kept_1(chroma) / kept_1(q.x + SMALL)), q.x);
}

fn color_of(hue_saturation_value: vec3f) -> vec3f {
    let turns = fract(hue_saturation_value.x + vec3f(1.0, 0.666666687, 0.333333343));
    let wheel = abs(fma(turns, vec3f(6.0), vec3f(-3.0)));
    let paler = fma(vec3f(hue_saturation_value.y), kept(kept(saturate(kept(wheel - 1.0))) - 1.0), vec3f(1.0));
    return kept(kept(paler) * hue_saturation_value.z);
}

fn log_from_linear(color: vec3f) -> vec3f {
    let dark = (log2(fma(color, vec3f(0.5), vec3f(1.525878e-05))) + 9.72000027) * kept(vec3f(0.0570776239));
    let bright = (log2(color) + 9.72000027) * kept(vec3f(0.0570776239));
    return select(bright, dark, color < vec3f(3.05175708e-05));
}

fn linear_from_log(color: vec3f) -> vec3f {
    let power = exp2(fma(color, vec3f(17.5200005), vec3f(-9.72000027)));
    let dark = kept(kept(power) - 1.52587891e-05);
    let bright = select(vec3f(65504.0), power, color < vec3f(1.46799636));
    return select(bright, dark + dark, color < vec3f(-0.301369876));
}

fn balanced(color: vec3f) -> vec3f {
    let cones = times(
        color,
        vec3f(0.390404999, 0.549941003, 0.00892631989),
        vec3f(0.070841603, 0.963172019, 0.00135775004),
        vec3f(0.0231081992, 0.128021002, 0.936245024),
    ) * kept(settings.balance.xyz);
    return times(
        cones,
        vec3f(2.85846996, -1.62879002, -0.0248910002),
        vec3f(-0.210181996, 1.15820003, 0.000324280991),
        vec3f(-0.0418119989, -0.118169002, 1.06867003),
    );
}

fn neutral_tonemap(color: vec3f) -> vec3f {
    let first = settings.neutral_1;
    let second = settings.neutral_2;
    let shoulder = kept_1(first.y * first.z);
    let toe = vec2f(kept_1(first.w * second.x), kept_1(first.w * second.y));
    let white = second.z;
    let base = kept_1(second.x / second.y);
    let brightest = fma(white, fma(first.x, white, shoulder), toe.x) / fma(white, fma(first.x, white, first.y), toe.y);
    let white_scale = kept_1(1.0 / kept_1(kept_1(brightest) - base));
    let scaled = kept(color * white_scale);
    let above = fma(scaled, fma(first.xxx, scaled, vec3f(shoulder)), toe.xxx);
    let mapped = above / fma(scaled, fma(first.xxx, scaled, first.yyy), toe.yyy);
    return kept(kept(white_scale * kept(kept(mapped) - base)) / second.w);
}

fn curved(color: vec3f) -> vec3f {
    let at = color + HALF_STEP;
    let master = vec3f(curves(at.r, 0.75).a, curves(at.g, 0.75).a, curves(at.b, 0.75).a) + HALF_STEP;
    return vec3f(curves(master.r, 0.75).r, curves(master.g, 0.75).g, curves(master.b, 0.75).b);
}

@fragment
fn generate(in: Fragment) -> @location(0) vec4f {
    zero = in.zero;
    let at = in.uv - settings.lut.yz;
    let red = fract(at.x * settings.lut.x);
    let place = vec3f(red, at.y, kept_1(at.x - kept_1(red / settings.lut.x)));
    let log_color = fma(place, settings.lut.www, vec3f(-0.386036009));
    let color = kept(kept(kept(exp2(kept(log_color * 13.6054821))) - 0.0479959995) * 0.179999992);
    let wide = times(
        color,
        vec3f(0.439700991, 0.382977992, 0.177334994),
        vec3f(0.0897922963, 0.813422978, 0.0967615992),
        vec3f(0.0175439995, 0.111543998, 0.870703995),
    );
    var graded = log_from_linear(min(max(wide, vec3f(0.0)), vec3f(65504.0)));
    graded = powered(fma(graded, settings.slope_and_hue_shift.xyz, settings.offset.xyz), settings.power.xyz);
    let tint = hue_saturation_value(graded);
    let by_saturation = curves(tint.y, 0.25).b;
    let by_hue = curves(tint.x, 0.25).g;
    let gray = kept_1(dot_3(graded, LUMINANCE));
    let by_gray = curves(gray, 0.25).a;
    let saturation =
        (by_saturation + by_saturation) * (by_hue + by_hue) * (by_gray + by_gray) * settings.saturation;
    graded = fma(vec3f(saturation), graded - gray, vec3f(gray));
    graded = fma(graded - MIDDLE_GRAY, vec3f(settings.contrast), vec3f(MIDDLE_GRAY));
    graded = times(
        linear_from_log(graded),
        vec3f(1.45143926, -0.236510754, -0.214928567),
        vec3f(-0.0765537769, 1.17622972, -0.0996759236),
        vec3f(0.00831614807, -0.00603244966, 0.997716308),
    );
    let slope = kept(kept(1.0 - settings.lift.xyz) * settings.gain.xyz);
    let lifted = fma(balanced(graded), slope, kept(settings.lift.xyz * settings.gain.xyz));
    graded = powered(lifted, settings.inverse_gamma.xyz);
    var turned = hue_saturation_value(graded);
    let hue = turned.x + settings.slope_and_hue_shift.w;
    let moved = kept_1(kept_1(curves(hue, 0.25).r - 0.5) + hue);
    turned.x = select(select(moved, moved - 1.0, 1.0 < moved), moved + 1.0, moved < 0.0);
    let mixed = times(
        color_of(turned),
        settings.channel_mixer_red.xyz,
        settings.channel_mixer_green.xyz,
        settings.channel_mixer_blue.xyz,
    );
    let final_color = times(
        mixed,
        vec3f(1.70504999, -0.621789992, -0.0832599998),
        vec3f(-0.130260006, 1.1408, -0.0105499998),
        vec3f(-0.0240000002, -0.128969997, 1.15296996),
    );
    return vec4f(curved(kept(neutral_tonemap(max(final_color, vec3f(0.0))))), 1.0);
}
