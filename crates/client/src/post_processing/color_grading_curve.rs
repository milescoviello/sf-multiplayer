use sf_maps::{Curve, Key};

#[derive(Clone, Debug)]
pub struct ColorGradingCurve {
    pub curve: Curve,
    pub loops: bool,
    pub zero_value: f32,
    pub range: f32,
    internal_looping_curve: Option<Curve>,
}

impl ColorGradingCurve {
    pub fn new(curve: Curve, zero_value: f32, loops: bool, [low, high]: [f32; 2]) -> Self {
        let square = f64::from(low) * f64::from(low) + f64::from(high) * f64::from(high);
        let range = f64::from(square as f32).sqrt() as f32;
        Self { curve, loops, zero_value, range, internal_looping_curve: None }
    }

    pub fn cache(&mut self) {
        let [first, .., last] = &self.curve.keys[..] else { return };
        if !self.loops {
            return;
        }
        let (mut before, mut after) = (*last, *first);
        before.time -= self.range;
        after.time += self.range;
        let looping = self.internal_looping_curve.get_or_insert_with(Curve::default);
        looping.keys.clone_from(&self.curve.keys);
        add_key(looping, before);
        add_key(looping, after);
    }

    pub fn evaluate(&self, time: f32, evaluate: fn(&Curve, f32) -> f32) -> f32 {
        if self.curve.keys.is_empty() {
            return self.zero_value;
        }
        if !self.loops || self.curve.keys.len() == 1 {
            return evaluate(&self.curve, time);
        }
        evaluate(self.internal_looping_curve.as_ref().expect("whoever asks has cached it"), time)
    }
}

fn add_key(curve: &mut Curve, key: Key) {
    let place = curve.keys.partition_point(|own| own.time < key.time);
    if curve.keys.get(place).is_none_or(|own| key.time < own.time) {
        curve.keys.insert(place, key);
    }
}
