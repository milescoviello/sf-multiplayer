use super::drawing::{Call, Format, Texture, Value};
use super::post_processing_context::PostProcessingContext;

pub const SHADER: &str = "Bloom";
const MOST_LEVELS: i32 = 16;

pub fn is_active(context: &PostProcessingContext) -> bool {
    let model = &context.profile.bloom;
    model.enabled && model.settings.intensity > 0.0 && !*context.interrupted
}

pub fn prepare(
    context: &mut PostProcessingContext,
    source: Texture,
    uber: &'static str,
    auto_exposure: Option<Texture>,
) {
    let bloom = context.profile.bloom.settings;
    let material = context.material(SHADER);
    let [width, height] = context.size().map(|side| side / 2);
    let format = if context.drawing.card.is_mobile { Format::Default } else { Format::DefaultHdr };
    let octaves = (f64::from(height as f32).ln() / 2_f64.ln()) as f32;
    let depth = (f64::from(octaves) + f64::from(bloom.radius) - 8.0) as f32;
    let whole_depth = depth as i32;
    let levels = whole_depth.clamp(1, MOST_LEVELS) as usize;
    let sample_scale = (0.5 + f64::from(depth) - f64::from(whole_depth as f32)) as f32;
    let drawing = &mut *context.drawing;
    let threshold = bloom.threshold_linear(drawing.natives);
    let knee = (f64::from(threshold) * f64::from(bloom.soft_knee) + f64::from(1e-5_f32)) as f32;
    drawing.say(Call::ForgetsKeywords(material));
    drawing.set(material, "_AutoExposure", Value::Texture(auto_exposure));
    drawing.set(material, "_Threshold", Value::Float(threshold));
    drawing.set_vector(material, "_Curve", [threshold - knee, knee * 2.0, 0.25 / knee]);
    drawing.set(material, "_PrefilterOffs", Value::Float(if bloom.anti_flicker { -0.5 } else { 0.0 }));
    drawing.set(material, "_SampleScale", Value::Float(sample_scale));
    if bloom.anti_flicker {
        drawing.say(Call::Enables(material, "ANTI_FLICKER"));
    }
    let filtered = context.get([width, height], format);
    context.drawing.blit(Some(source), Some(filtered), material, 0);
    let mut last = filtered;
    let mut smaller = Vec::with_capacity(levels);
    for level in 0..levels {
        let size = context.drawing.size(last).map(|side| side / 2);
        let next = context.get(size, format);
        context.drawing.blit(Some(last), Some(next), material, if level == 0 { 1 } else { 2 });
        smaller.push(next);
        last = next;
    }
    let mut larger = vec![None; levels];
    for level in (0..levels - 1).rev() {
        let base = smaller[level];
        context.drawing.set(material, "_BaseTex", Value::Texture(Some(base)));
        let size = context.drawing.size(base);
        let next = context.get(size, format);
        context.drawing.blit(Some(last), Some(next), material, 3);
        larger[level] = Some(next);
        last = next;
    }
    for (small, large) in smaller.into_iter().zip(larger) {
        context.release(small);
        if let Some(large) = large.filter(|large| *large != last) {
            context.release(large);
        }
    }
    context.release(filtered);
    let drawing = &mut *context.drawing;
    drawing.set(uber, "_BloomTex", Value::Texture(Some(last)));
    drawing.set_vector(uber, "_Bloom_Settings", [sample_scale, bloom.intensity]);
    if bloom.lens_dirt_intensity > 0.0 && bloom.lens_dirt.is_some() {
        drawing.set(uber, "_Bloom_DirtTex", Value::Texture(bloom.lens_dirt));
        drawing.set(uber, "_Bloom_DirtIntensity", Value::Float(bloom.lens_dirt_intensity));
        drawing.say(Call::Enables(uber, "BLOOM_LENS_DIRT"));
    } else {
        drawing.say(Call::Enables(uber, "BLOOM"));
    }
}
