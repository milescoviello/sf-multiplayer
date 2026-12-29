use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Curve, Result};

use crate::wobble::Wobble;
use crate::{FromScript, records};

const RISES: usize = 0;
const FALLS: usize = 1;
const HOVERS: usize = 2;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ValueCurve {
    pub animation: Curve,
    pub duration: f32,
    pub wait_duration: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ValueAnimation {
    pub curves: Vec<ValueCurve>,
    pub current_animation_id: usize,
    current_animation_position: f32,
    wait: f32,
}

impl FromScript for ValueAnimation {
    const SCRIPT: &'static str = "ValueAnimation";

    fn from_values(values: &Record) -> Result<Self> {
        let curve = |values: &Record| {
            Ok(ValueCurve {
                animation: values.curve("animation")?.clone(),
                duration: values.number("duration")?,
                wait_duration: values.number("waitDuration")?,
            })
        };
        let curves = records(values, "curves")?.into_iter().map(curve).collect::<Result<_>>()?;
        let current_animation_id = values.integer("currentAnimationID")? as usize;
        Ok(Self { curves, current_animation_id, ..Self::default() })
    }
}

impl ValueAnimation {
    pub(crate) fn update(&mut self, wobble: &mut Wobble, seconds: f32) {
        self.wait -= seconds;
        if self.wait > 0.0 {
            return;
        }
        let Some(curve) = self.curves.get(self.current_animation_id) else { return };
        let passed = f64::from(seconds) / f64::from(curve.duration);
        self.current_animation_position = (f64::from(self.current_animation_position) + passed) as f32;
        if self.current_animation_position > 1.0 {
            (self.current_animation_position, self.wait) = (0.0, curve.wait_duration);
        }
        wobble.input_velocity = sf_maps::evaluate(&curve.animation, self.current_animation_position);
    }

    pub(crate) fn set_by_velocity(&mut self, upward: f32) {
        const FAST: f32 = 3.0;
        self.current_animation_id = if upward > FAST {
            RISES
        } else if upward < -FAST {
            FALLS
        } else {
            HOVERS
        };
    }
}
