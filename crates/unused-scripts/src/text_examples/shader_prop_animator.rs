use sf_maps::{Curve, evaluate};

use super::engine::{Engine, Wait};

#[derive(Clone, Debug, Default)]
pub struct ShaderPropAnimator {
    pub glow_curve: Curve,
    pub frame: f32,
}

impl ShaderPropAnimator {
    pub fn start(&mut self, glow_power: &mut f32, engine: &mut impl Engine) -> Wait {
        self.frame = engine.random().between(0.0, 1.0);
        self.animate_properties(glow_power, engine)
    }

    pub fn animate_properties(&mut self, glow_power: &mut f32, engine: &mut impl Engine) -> Wait {
        *glow_power = evaluate(&self.glow_curve, self.frame);
        let further = f64::from(engine.delta_time()) * f64::from(engine.random().between(0.2, 0.3));
        self.frame = (f64::from(self.frame) + further) as f32;
        Wait::EndOfFrame
    }
}
