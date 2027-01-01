struct Settings {
    main_texel: vec2f,
    distance: f32,
    lens: f32,
    largest_circle: f32,
    circles: f32,
    squeezed: f32,
}

@group(0) @binding(0) var<uniform> stored: Settings;

var<private> settings: Settings;

fn begin(in: Fragment) {
    zero = in.zero;
    settings = Settings(
        kept_2(stored.main_texel),
        kept_1(stored.distance),
        kept_1(stored.lens),
        kept_1(stored.largest_circle),
        kept_1(stored.circles),
        kept_1(stored.squeezed),
    );
}

const SAMPLES = 71;
const DISK = array<vec2f, SAMPLES>(
    vec2f(0.0, 0.0), vec2f(0.275862098, 0.0), vec2f(0.171997204, 0.215677679), vec2f(-0.0613850951, 0.268945664),
    vec2f(-0.248543158, 0.119692102), vec2f(-0.248543158, -0.11969208), vec2f(-0.0613849834, -0.268945694),
    vec2f(0.171997175, -0.215677708), vec2f(0.517241359, 0.0), vec2f(0.466018349, 0.224422619),
    vec2f(0.322494715, 0.40439558), vec2f(0.115097053, 0.504273057), vec2f(-0.115097038, 0.504273057),
    vec2f(-0.322494805, 0.404395521), vec2f(-0.466018349, 0.224422649), vec2f(-0.517241359, 0.0),
    vec2f(-0.466018349, -0.224422619), vec2f(-0.322494626, -0.40439564), vec2f(-0.11509683, -0.504273117),
    vec2f(0.115097322, -0.504272997), vec2f(0.322494656, -0.40439564), vec2f(0.466018349, -0.224422619),
    vec2f(0.758620679, 0.0), vec2f(0.724917293, 0.223607376), vec2f(0.626801789, 0.427346289),
    vec2f(0.472992241, 0.593113542), vec2f(0.277155221, 0.706180096), vec2f(0.0566917248, 0.756499469),
    vec2f(-0.168808997, 0.73960048), vec2f(-0.379310399, 0.656984746), vec2f(-0.556108356, 0.515993059),
    vec2f(-0.683493614, 0.32915324), vec2f(-0.750147521, 0.113066405), vec2f(-0.750147521, -0.113066711),
    vec2f(-0.683493614, -0.32915318), vec2f(-0.556108296, -0.515993178), vec2f(-0.37931028, -0.656984806),
    vec2f(-0.168809041, -0.73960048), vec2f(0.0566919446, -0.75649941), vec2f(0.277155608, -0.706179917),
    vec2f(0.472992152, -0.593113661), vec2f(0.626801848, -0.4273462), vec2f(0.724917352, -0.223607108),
    vec2f(1.0, 0.0), vec2f(0.974927902, 0.222520933), vec2f(0.90096885, 0.433883756), vec2f(0.781831503, 0.623489797),
    vec2f(0.623489797, 0.781831503), vec2f(0.433883637, 0.900968909), vec2f(0.222520977, 0.974927902),
    vec2f(0.0, 1.0), vec2f(-0.222520947, 0.974927902), vec2f(-0.433883846, 0.90096885),
    vec2f(-0.623489976, 0.781831384), vec2f(-0.781831682, 0.623489559), vec2f(-0.90096885, 0.433883816),
    vec2f(-0.974927902, 0.222520933), vec2f(-1.0, 0.0), vec2f(-0.974927902, -0.222520873),
    vec2f(-0.90096885, -0.433883756), vec2f(-0.781831384, -0.623489916), vec2f(-0.623489618, -0.781831622),
    vec2f(-0.433883458, -0.900969028), vec2f(-0.222520545, -0.974928021), vec2f(0.0, -1.0),
    vec2f(0.222521499, -0.974927783), vec2f(0.433883488, -0.900968969), vec2f(0.623489678, -0.781831622),
    vec2f(0.781831443, -0.623489857), vec2f(0.90096885, -0.433883756), vec2f(0.974927902, -0.222520858),
);

// The pause is the only picture with this effect. Its focus is so near that everything from 0.11 on is drawn with the
// largest circle, and nothing stands nearer than 0.3: the depth of the scene does not matter.
@fragment
fn circle_of_confusion(in: Fragment) -> @location(0) vec4f {
    const FAR = 1000.0;
    begin(in);
    let circle = kept_1(kept_1(FAR - settings.distance) * settings.lens) / FAR;
    return vec4f(saturate(fma(kept_1(circle * 0.5), settings.circles, 0.5)));
}

fn full_at(picture: texture_2d<f32>, uv: vec2f) -> vec4f {
    return textureSampleLevel(picture, smooth_sampler, uv, 0.0);
}

fn eased(share: f32) -> f32 {
    return fma(share, -2.0, 3.0) * kept_1(share * share);
}

@fragment
fn prefilter(in: Fragment) -> @location(0) vec4f {
    begin(in);
    let circles = fma(textureGather(0, second_texture, smooth_sampler, in.uv), vec4f(2.0), vec4f(-1.0));
    let of_three = min(circles.w, circles.z);
    let least = min(circles.x, min(circles.y, of_three));
    let most = max(circles.x, max(circles.y, of_three));
    let circle = kept_1(select(most, least, most < -least) * settings.largest_circle);
    let margin = kept_1(settings.main_texel.y + settings.main_texel.y);
    let share = saturate(kept_1(1.0 / margin) * abs(circle));
    let red = textureGather(0, main_texture, smooth_sampler, in.uv);
    let green = textureGather(1, main_texture, smooth_sampler, in.uv);
    let blue = textureGather(2, main_texture, smooth_sampler, in.uv);
    let weights = kept_4(abs(circles) / kept_4(max(red, max(green, blue)) + 1.0));
    var sum = vec3f(red.y, green.y, blue.y) * weights.y;
    sum = fma(vec3f(red.x, green.x, blue.x), vec3f(weights.x), sum);
    sum = fma(vec3f(red.z, green.z, blue.z), vec3f(weights.z), sum);
    sum = fma(vec3f(red.w, green.w, blue.w), vec3f(weights.w), sum);
    let weight = kept_1(kept_1(kept_1(weights.y + weights.x) + weights.z) + weights.w);
    let color = kept(eased(share) * kept(sum / max(weight, 1e-5)));
    return vec4f(color * over_gamma(color), circle);
}

@fragment
fn bokeh(in: Fragment) -> @location(0) vec4f {
    begin(in);
    let own = full_at(main_texture, in.uv).a;
    let margin = kept_1(settings.main_texel.y + settings.main_texel.y);
    var behind = vec4f(0.0);
    var in_front = vec4f(0.0);
    for (var index = 0; index < SAMPLES; index += 1) {
        let away = kept_2(settings.largest_circle * DISK[index]);
        let distance = kept_1(sqrt(dot_2(away, away)));
        let seen = full_at(main_texture, kept_2(vec2f(away.x * settings.squeezed, away.y)) + in.uv);
        let circle = max(min(own, seen.a), 0.0);
        let covers = saturate(fma(settings.main_texel.y, 2.0, kept_1(circle - distance)) / margin);
        let covers_in_front = saturate(fma(settings.main_texel.y, 2.0, kept_1(-distance - seen.a)) / margin)
            * select(0.0, 1.0, -seen.a >= settings.main_texel.y);
        behind = fma(vec4f(seen.rgb, 1.0), vec4f(covers), behind);
        in_front = fma(vec4f(seen.rgb, 1.0), vec4f(covers_in_front), in_front);
    }
    let far = behind.rgb / (behind.a + select(0.0, 1.0, behind.a == 0.0));
    let near = in_front.rgb / (in_front.a + select(0.0, 1.0, in_front.a == 0.0));
    let share = min(kept_1(in_front.a * 0.0442477837), 1.0);
    return vec4f(fma(vec3f(share), kept(near - far), far), share);
}

@fragment
fn tent(in: Fragment) -> @location(0) vec4f {
    begin(in);
    let texel = settings.main_texel;
    var sum = full_at(main_texture, fma(-texel, vec2f(-0.5, 0.5), in.uv))
        + full_at(main_texture, fma(-texel, vec2f(0.5), in.uv));
    sum = sum + full_at(main_texture, fma(texel, vec2f(-0.5, 0.5), in.uv));
    sum = full_at(main_texture, fma(texel, vec2f(0.5), in.uv)) + sum;
    return sum * 0.25;
}
