struct Settings {
    dithering: vec4f,
    quality: vec3f,
    has_dithering: u32,
}

@group(0) @binding(0) var<uniform> stored: Settings;

var<private> settings: Settings;

fn begin(in: Fragment) {
    zero = in.zero;
    settings = Settings(
        kept_4(stored.dithering),
        kept(stored.quality),
        stored.has_dithering,
    );
}

fn luma(uv: vec2f) -> f32 {
    return smooth_at(main_texture, uv).g;
}

const SEARCH_STEPS = array<f32, 11>(1.0, 1.0, 1.0, 1.0, 1.5, 2.0, 2.0, 2.0, 2.0, 4.0, 8.0);

// FXAA 3.11 at quality preset 39 with green as its brightness, the way the game compiles it.
fn smoothed(uv: vec2f) -> vec3f {
    let texel = 1.0 / kept_2(vec2f(textureDimensions(main_texture)));
    let middle = smooth_at(main_texture, uv);
    let center = middle.g;
    let south = luma(fma(texel, vec2f(0.0, 1.0), uv));
    let east = luma(fma(texel, vec2f(1.0, 0.0), uv));
    let north = luma(fma(texel, vec2f(0.0, -1.0), uv));
    let west = luma(fma(texel, vec2f(-1.0, 0.0), uv));
    let brightest = max(max(max(center, south), east), max(west, north));
    let range = brightest - min(min(min(center, south), east), min(west, north));
    if range < max(brightest * settings.quality.y, settings.quality.z) {
        return middle;
    }
    let north_west = luma(uv - texel);
    let south_east = luma(uv + texel);
    let north_east = luma(fma(texel, vec2f(1.0, -1.0), uv));
    let south_west = luma(fma(texel, vec2f(-1.0, 1.0), uv));
    let upright = south + north;
    let sideways = east + west;
    let on_east = south_east + north_east;
    let on_west = north_west + south_west;
    let across = fma(abs(fma(center, -2.0, upright)), 2.0, abs(fma(east, -2.0, on_east)))
        + abs(fma(west, -2.0, on_west));
    let upward = fma(abs(fma(center, -2.0, sideways)), 2.0, abs(fma(north, -2.0, north_west + north_east)))
        + abs(fma(south, -2.0, south_east + south_west));
    let is_level = across >= upward;
    let around = fma(upright + sideways, 2.0, on_east + on_west);
    let one_side = select(west, north, is_level);
    let other_side = select(east, south, is_level);
    let is_first = abs(one_side - center) >= abs(other_side - center);
    let gradient = max(abs(other_side - center), abs(one_side - center)) * 0.25;
    let side = select(texel.x, texel.y, is_level) * select(1.0, -1.0, is_first);
    let sum_at_edge = select(center + other_side, center + one_side, is_first);
    let blur = saturate(1.0 / range * abs(fma(around, 0.0833333358, -center)));
    let eased = blur * blur * fma(blur, -2.0, 3.0);
    let along = select(vec2f(0.0, texel.y), vec2f(texel.x, 0.0), is_level);
    let moved = fma(vec2f(side), vec2f(0.5), uv);
    let start = select(vec2f(moved.x, uv.y), vec2f(uv.x, moved.y), is_level);
    var back = start - along;
    var ahead = start + along;
    var back_end = fma(-sum_at_edge, 0.5, luma(back));
    var ahead_end = fma(-sum_at_edge, 0.5, luma(ahead));
    for (var index = 0; index < 11; index += 1) {
        let is_back_done = abs(back_end) >= gradient;
        let is_ahead_done = abs(ahead_end) >= gradient;
        if is_back_done && is_ahead_done {
            break;
        }
        if !is_back_done {
            back = fma(-along, vec2f(SEARCH_STEPS[index]), back);
        }
        if !is_ahead_done {
            ahead = fma(along, vec2f(SEARCH_STEPS[index]), ahead);
        }
        if index < 10 {
            if !is_back_done {
                back_end = fma(-sum_at_edge, 0.5, luma(back));
            }
            if !is_ahead_done {
                ahead_end = fma(-sum_at_edge, 0.5, luma(ahead));
            }
        }
    }
    let to_back = select(uv.y - back.y, uv.x - back.x, is_level);
    let to_ahead = select(ahead.y - uv.y, ahead.x - uv.x, is_level);
    let is_below = fma(-sum_at_edge, 0.5, center) < 0.0;
    let nearer_end = select(ahead_end, back_end, to_back < to_ahead);
    let is_crossed = (nearer_end < 0.0) != is_below;
    let shift = select(0.0, fma(min(to_ahead, to_back), -(1.0 / (to_back + to_ahead)), 0.5), is_crossed);
    let offset = max(eased * eased * settings.quality.x, shift);
    let place = fma(vec2f(offset), vec2f(side), uv);
    return smooth_at(main_texture, select(vec2f(place.x, uv.y), vec2f(uv.x, place.y), is_level));
}

@fragment
fn fxaa(in: Fragment) -> @location(0) vec4f {
    begin(in);
    var color = smoothed(in.uv);
    if settings.has_dithering != 0u {
        color = fma(vec3f(dither(in.uv, settings.dithering)), vec3f(0.00392156886), color);
    }
    return vec4f(color, 1.0);
}
